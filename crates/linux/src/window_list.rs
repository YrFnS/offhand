//! The windows the window manager manages, as it lists them in
//! `_NET_CLIENT_LIST` (EWMH), each with what is known of the process
//! behind it.

use std::cmp::Reverse;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{Window, WindowHandle};
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, GetPropertyReply, Window as Id};

use crate::dialog::MARK;
use crate::listed::{Owner, Seen};
use crate::process;
use crate::x11::{Desktop, lost, there};

/// How much of a title is read, in units of four bytes.
// shortcut: a title longer than 4096 bytes is cut; read the rest (the reply
// says how much is left) if a real title ever is.
const TITLE_LONGS: u32 = 1024;
/// How many of the types a window names are read. EWMH has thirteen.
const TYPES_MOST: u32 = 32;

/// The process behind a window, as the window and `/proc` report it at one
/// moment.
pub(crate) struct Maker {
    /// The process id the window carries in `_NET_WM_PID`. It is what the
    /// window's own app wrote there, not what the server knows; None when
    /// the app wrote none.
    pub(crate) pid: Option<u32>,
    /// When that process started, or None when `/proc` does not show it.
    pub(crate) started: Option<u64>,
    /// The name of its program, or empty when nothing says which it is.
    name: String,
}

impl Maker {
    pub(crate) const fn seen(&self) -> Seen {
        match (self.pid, self.started) {
            (Some(process), Some(started)) => Seen::Owned(Owner { process, started }),
            (Some(_), None) | (None, _) => Seen::Unknown,
        }
    }
}

/// The managed windows from the one in front to the one at the back, each
/// with the process behind it, without the panels and the desktop windows
/// (`furniture`). Where the window manager publishes no stacking order, they
/// come in the order they were first shown in, and so does what that order
/// leaves out, after the rest.
pub(crate) fn made(desktop: &Desktop) -> Result<Vec<(Window, Maker)>, Error> {
    let atoms = desktop.atoms;
    let clients = desktop.property(desktop.root, atoms._NET_CLIENT_LIST, u32::MAX)?;
    let Some(clients) = clients.filter(|clients| clients.type_ != x11rb::NONE) else {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "this desktop's window manager publishes no list of its windows \
             (_NET_CLIENT_LIST), and offhand lists the windows through it",
        ));
    };
    let active = active(desktop)?;
    let (question, own) = (question_mark(desktop)?, process::read(std::process::id()).1);
    let mut found = Vec::new();
    for id in clients.value32().into_iter().flatten() {
        // A window that closed while it was listed is left out.
        if let Some((mut window, maker)) = read(desktop, id)? {
            if furniture(desktop, id)? || asks(desktop, id, question, &maker, &own)? {
                continue;
            }
            window.focused = active == Some(id);
            found.push((window, maker));
        }
    }
    let stack = stacked(desktop)?;
    let place = |window: &Window| {
        stack
            .iter()
            .position(|id| u64::from(*id) == window.handle.0)
    };
    found.sort_by_key(|(window, _)| Reverse(place(window)));
    Ok(found)
}

/// Whether the window `id` is a part of the desktop itself and no app's
/// window: a panel or the window behind all others, as its
/// `_NET_WM_WINDOW_TYPE` (EWMH) says. The property names types from the one
/// that fits best to the one that fits least, and a desktop's own type may
/// come first, so any of them counts.
fn furniture(desktop: &Desktop, id: Id) -> Result<bool, Error> {
    let atoms = desktop.atoms;
    let kinds = [
        atoms._NET_WM_WINDOW_TYPE_DOCK,
        atoms._NET_WM_WINDOW_TYPE_DESKTOP,
    ];
    let named = desktop.property(id, atoms._NET_WM_WINDOW_TYPE, TYPES_MOST)?;
    let named = named.as_ref().and_then(GetPropertyReply::value32);
    Ok(named.is_some_and(|mut named| named.any(|kind| kinds.contains(&kind))))
}

/// The window the window manager says has the keyboard.
pub(crate) fn active(desktop: &Desktop) -> Result<Option<Id>, Error> {
    let active = desktop.property(desktop.root, desktop.atoms._NET_ACTIVE_WINDOW, 1)?;
    Ok(active.as_ref().and_then(first_number))
}

/// The window that `id` says it is a dialog of (`WM_TRANSIENT_FOR`, ICCCM).
pub(crate) fn dialog_of(desktop: &Desktop, id: Id) -> Result<Option<Id>, Error> {
    let of = desktop.property(id, AtomEnum::WM_TRANSIENT_FOR.into(), 1)?;
    Ok(of.as_ref().and_then(first_number))
}

/// The managed windows from the one at the back to the one in front, or
/// none where the window manager does not say.
fn stacked(desktop: &Desktop) -> Result<Vec<Id>, Error> {
    let stack = desktop.atoms._NET_CLIENT_LIST_STACKING;
    let stack = desktop.property(desktop.root, stack, u32::MAX)?;
    let ids = stack.as_ref().and_then(GetPropertyReply::value32);
    Ok(ids.map(Iterator::collect).unwrap_or_default())
}

/// The atom of the mark of a question window (`dialog::MARK`), or None
/// when no program has made one on this server.
fn question_mark(desktop: &Desktop) -> Result<Option<Atom>, Error> {
    let asked = desktop.conn().intern_atom(true, MARK.as_bytes());
    let atom = asked.map_err(lost)?.reply().map_err(lost)?.atom;
    Ok((atom != x11rb::NONE).then_some(atom))
}

/// Whether a question of an offhand shows on this display now, or is about to:
/// a window that carries the mark, among those the window manager manages,
/// those it does not, and those that wrote themselves on the root when they
/// unmapped the drawings (`overlay::asking`), which a window manager may keep
/// in a frame and in no list. Nothing an agent drew shows meanwhile
/// (`drawn_rules`).
/// Any window with the mark counts, whoever made it: one too many takes a
/// drawing away, and never leaves one beside a question.
pub(crate) fn asked(desktop: &Desktop) -> Result<bool, Error> {
    let Some(mark) = question_mark(desktop)? else {
        return Ok(false);
    };
    let conn = desktop.conn();
    let managed = desktop.property(desktop.root, desktop.atoms._NET_CLIENT_LIST, u32::MAX)?;
    let managed = managed.as_ref().and_then(GetPropertyReply::value32);
    let mut windows: Vec<Id> = managed.map(Iterator::collect).unwrap_or_default();
    let loose = conn.query_tree(desktop.root).map_err(lost)?;
    windows.extend(loose.reply().map_err(lost)?.children);
    windows.extend(crate::overlay::asking(desktop)?);
    // All are asked before any is answered: one trip to the server.
    let mut marks = Vec::new();
    for id in windows {
        let asked = conn.get_property(false, id, mark, AtomEnum::ANY, 0, 1);
        marks.push(asked.map_err(lost)?);
    }
    let mut asked = false;
    for marked in marks {
        // One that closed meanwhile carries none.
        let marked = there(marked.reply())?;
        asked |= marked.is_some_and(|read| read.type_ != x11rb::NONE);
    }
    Ok(asked)
}

/// Whether the window `id` is a question of offhand's own program, which
/// no caller of offhand may list, read or act on: it carries the mark and
/// is made by a program of the name of this one. A copy of offhand in
/// another process is as much ours as this process is, as on Windows.
fn asks(
    desktop: &Desktop,
    id: Id,
    mark: Option<Atom>,
    maker: &Maker,
    own: &str,
) -> Result<bool, Error> {
    let Some(mark) = mark.filter(|_| !own.is_empty() && maker.name == own) else {
        return Ok(false);
    };
    let marked = desktop.property(id, mark, 1)?;
    Ok(marked.is_some_and(|read| read.type_ != x11rb::NONE))
}

/// Whether the window manager lists the window `id`, and no other window
/// of the process `process` under the title `named` (`sole_of`).
pub(crate) fn sole(desktop: &Desktop, id: Id, process: u32, named: &str) -> Result<bool, Error> {
    let clients = desktop.atoms._NET_CLIENT_LIST;
    let clients = desktop.property(desktop.root, clients, u32::MAX)?;
    let clients = clients.as_ref().and_then(GetPropertyReply::value32);
    let mut listed = Vec::new();
    for client in clients.into_iter().flatten() {
        let by = desktop.property(client, desktop.atoms._NET_WM_PID, 1)?;
        listed.push((client, by.as_ref().and_then(first_number)));
    }
    sole_of(&listed, id, process, named, |id| title(desktop, id))
}

/// Whether `id` is the one window of `listed`, each with the process it
/// names, that is of the process `process` and has the title `named`, the
/// whole of it and to the letter. `title` reads a window's title, and is
/// asked for the windows of that process only. A window that is not listed
/// is not the one, whatever else is: the one that is listed under its title
/// is then another.
pub(crate) fn sole_of(
    listed: &[(Id, Option<u32>)],
    id: Id,
    process: u32,
    named: &str,
    mut title: impl FnMut(Id) -> Result<Option<String>, Error>,
) -> Result<bool, Error> {
    let mut alike = Vec::new();
    for (window, by) in listed {
        if *by == Some(process) && title(*window)?.as_deref() == Some(named) {
            alike.push(*window);
        }
    }
    Ok(alike == [id])
}

/// What is seen right now of the window `id` names.
pub(crate) fn seen(desktop: &Desktop, id: Id) -> Result<Seen, Error> {
    Ok(maker(desktop, id)?.map_or(Seen::Gone, |maker| maker.seen()))
}

/// `inner`, what the app of the window `id` draws in, with the frame the
/// window manager put around it: `_NET_FRAME_EXTENTS` holds how wide that
/// is on the left, the right, the top and the bottom. `inner` itself when
/// the window manager says nothing.
pub(crate) fn framed(desktop: &Desktop, id: Id, inner: Bounds) -> Result<Bounds, Error> {
    let edges = desktop.property(id, desktop.atoms._NET_FRAME_EXTENTS, 4)?;
    let edges = edges.as_ref().and_then(GetPropertyReply::value32);
    let edges: Vec<u32> = edges.map(Iterator::collect).unwrap_or_default();
    let [left, right, top, bottom] = edges[..] else {
        return Ok(inner);
    };
    Ok(Bounds {
        x: inner.x.saturating_sub_unsigned(left),
        y: inner.y.saturating_sub_unsigned(top),
        width: inner.width.saturating_add(left).saturating_add(right),
        height: inner.height.saturating_add(top).saturating_add(bottom),
    })
}

/// The window `id` names, without the keyboard, and the process behind it.
/// None when the window is gone.
pub(crate) fn read(desktop: &Desktop, id: Id) -> Result<Option<(Window, Maker)>, Error> {
    let conn = desktop.conn();
    let size = conn.get_geometry(id).map_err(lost)?;
    // The window's own corner on the root window: its place on the desktop.
    let corner = conn.translate_coordinates(id, desktop.root, 0, 0);
    let corner = corner.map_err(lost)?;
    let (Some(size), Some(corner)) = (there(size.reply())?, there(corner.reply())?) else {
        return Ok(None);
    };
    let (Some(maker), Some(title)) = (maker(desktop, id)?, title(desktop, id)?) else {
        return Ok(None);
    };
    let window = Window {
        handle: WindowHandle(id.into()),
        app: maker.name.clone(),
        title,
        // What the app draws in: the frame the window manager puts around
        // it is another window, and is not counted.
        bounds: Bounds {
            x: corner.dst_x.into(),
            y: corner.dst_y.into(),
            width: size.width.into(),
            height: size.height.into(),
        },
        focused: false,
    };
    Ok(Some((window, maker)))
}

/// The process behind the window `id` names. None when the window is gone.
fn maker(desktop: &Desktop, id: Id) -> Result<Option<Maker>, Error> {
    let Some(written) = desktop.property(id, desktop.atoms._NET_WM_PID, 1)? else {
        return Ok(None);
    };
    let pid = first_number(&written).filter(|&pid| pid != 0);
    let (started, name) = pid.map_or((None, String::new()), process::read);
    Ok(Some(Maker { pid, started, name }))
}

/// The window's title: the one EWMH keeps in UTF-8, or else the older
/// `WM_NAME`. Empty when the window has neither; None when it is gone.
fn title(desktop: &Desktop, id: Id) -> Result<Option<String>, Error> {
    let names = [desktop.atoms._NET_WM_NAME, AtomEnum::WM_NAME.into()];
    let names = names.into_iter();
    let reads = names.map(|name| desktop.property(id, name, TITLE_LONGS));
    first_text(reads, desktop.atoms.UTF8_STRING)
}

/// The first text among `reads`, the reads of a window's name properties
/// in the order they are believed, of which a later one is made only when
/// the ones before hold no text. `utf8` is the type of a UTF-8 property.
/// Empty when none holds text; None when the window is gone.
pub(crate) fn first_text(
    reads: impl Iterator<Item = Result<Option<GetPropertyReply>, Error>>,
    utf8: Atom,
) -> Result<Option<String>, Error> {
    for read in reads {
        let Some(read) = read? else {
            return Ok(None);
        };
        if let Some(title) = text(&read, read.type_ == utf8) {
            return Ok(Some(title));
        }
    }
    Ok(Some(String::new()))
}

/// A text property as a string, or None when it holds no text: it is not
/// set, is empty, or is not in bytes. One that is not UTF-8 is Latin-1.
// shortcut: compound text, which old apps used for titles outside Latin-1,
// is read as Latin-1 too; decode it if a real title ever comes out wrong.
pub(crate) fn text(read: &GetPropertyReply, utf8: bool) -> Option<String> {
    if read.format != 8 || read.value.is_empty() {
        return None;
    }
    Some(if utf8 {
        String::from_utf8_lossy(&read.value).into_owned()
    } else {
        read.value.iter().map(|&byte| char::from(byte)).collect()
    })
}

/// The first number of a property that holds 32-bit numbers.
fn first_number(read: &GetPropertyReply) -> Option<u32> {
    read.value32()?.next()
}
