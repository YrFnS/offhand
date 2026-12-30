//! A window of offhand's own that lies over the person's desktop and takes
//! nothing from it.
//!
//! No window manager manages it (override-redirect), so it is never given the
//! keyboard, is on no taskbar and in no list of windows. Its input shape is
//! empty (the Shape extension), so each click and each move of the pointer
//! goes to what is under it. So `point_shows` passes it over: what a click at
//! a point goes to is the window below.
//!
//! It carries a mark (`MARK`), by which any offhand knows it. X has no way to
//! keep a window out of a picture of the screen, so a picture that it would be
//! in is taken without it: it is unmapped, what is under it is given a moment
//! to draw itself again, and it is mapped again after (`Aside`). A picture the
//! server keeps of one window alone needs none of that.
//!
//! A question that is about to be shown unmaps every overlay of a drawing
//! itself, and writes on each that it did (`hide_drawings`): who made the
//! overlay maps it again once that question is gone (`hid`, `show`).

use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::perception::Bounds;
use x11rb::connection::Connection as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClipOrdering, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux,
    GetPropertyReply, PropMode, StackMode, Window as Id, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::capture::Still;
use crate::drawn_rules::{NOTED, noted};
use crate::process;
use crate::stacking::{self, overlap};
use crate::window_list;
use crate::x11::{Desktop, lost, there};

/// The property of such a window, which holds what it is for.
const MARK: &str = "_OFFHAND_OVER";

/// The property of an overlay that a question unmapped: the window of that
/// question. On the root it holds the windows of the questions that are open.
const ASKED: &str = "_OFFHAND_ASKED";

/// How long an app has to draw what an overlay lay over, once that is gone.
/// The server tells the app at once; one that is busy for longer leaves the
/// place as it was filled last, which is with its background or not at all.
const DRAWS: Duration = Duration::from_millis(100);

/// The longest one may be missing for a picture. One that is missing for
/// longer was hidden by something else, and is put back by who made it.
pub(crate) const MISSED: Duration = Duration::from_secs(2);

/// What an overlay is for, as its mark says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The view of an agent's own desktop.
    View = 1,
    /// A part of what `drawn` draws for the person.
    Drawing = 2,
}

/// Makes one at `place`, in the colour `background`, not mapped yet. It goes
/// with the connection of `desktop`.
pub(crate) fn make(
    desktop: &Desktop,
    kind: Kind,
    place: Bounds,
    background: u32,
) -> Result<Id, Error> {
    let conn = desktop.conn();
    let id = conn.generate_id().map_err(lost)?;
    let look = CreateWindowAux::new()
        .override_redirect(1)
        .background_pixel(background);
    let class = WindowClass::INPUT_OUTPUT;
    let (x, y, width, height) = shorts(place);
    let made = conn.create_window(0, id, desktop.root, x, y, width, height, 0, class, 0, &look);
    made.map_err(lost)?.check().map_err(lost)?;
    // No rectangle: no point of it takes the pointer. A server that does not
    // know the extension gets no overlay, which would swallow clicks there.
    let through = conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[]);
    through.map_err(lost)?.check().map_err(lost)?;
    let mark = conn.intern_atom(false, MARK.as_bytes()).map_err(lost)?;
    let mark = mark.reply().map_err(lost)?.atom;
    let number = AtomEnum::CARDINAL;
    let replace = PropMode::REPLACE;
    conn.change_property32(replace, id, mark, number, &[kind as u32])
        .map_err(lost)?;
    let own = [std::process::id()];
    conn.change_property32(replace, id, desktop.atoms._NET_WM_PID, number, &own)
        .map_err(lost)?;
    conn.flush().map_err(lost)?;
    Ok(id)
}

fn shorts(place: Bounds) -> (i16, i16, u16, u16) {
    let at = |at: i32| i16::try_from(at).unwrap_or_default();
    let size = |size: u32| u16::try_from(size.max(1)).unwrap_or(u16::MAX);
    (
        at(place.x),
        at(place.y),
        size(place.width),
        size(place.height),
    )
}

/// Puts the overlay `id` at `place`, above every window there is now where
/// `above` says so.
pub(crate) fn put(desktop: &Desktop, id: Id, place: Bounds, above: bool) -> Result<(), Error> {
    let mut to = ConfigureWindowAux::new()
        .x(place.x)
        .y(place.y)
        .width(place.width.max(1))
        .height(place.height.max(1));
    if above {
        to = to.stack_mode(StackMode::ABOVE);
    }
    let sent = desktop.conn().configure_window(id, &to);
    sent.map(drop).map_err(lost)
}

/// Whether `id` is an overlay of an offhand, this one or another: it carries
/// the mark, takes no point, and is made by a program of this one's name.
pub(crate) fn is_one(desktop: &Desktop, id: Id) -> Result<bool, Error> {
    let conn = desktop.conn();
    let asked = conn.intern_atom(true, MARK.as_bytes()).map_err(lost)?;
    let mark = asked.reply().map_err(lost)?.atom;
    if mark == x11rb::NONE {
        return Ok(false);
    }
    let marked = desktop.property(id, mark, 1)?;
    if marked.is_none_or(|read| read.type_ == x11rb::NONE) {
        return Ok(false);
    }
    let through = conn.shape_get_rectangles(id, SK::INPUT).map_err(lost)?;
    let Some(through) = there(through.reply())? else {
        return Ok(false);
    };
    let Some((_, maker)) = window_list::read(desktop, id)? else {
        return Ok(false);
    };
    let own = process::read(std::process::id()).1;
    let made = maker.pid.map(|pid| process::read(pid).1);
    Ok(through.rectangles.is_empty() && !own.is_empty() && made == Some(own))
}

/// The overlays that are mapped now, each with its place.
pub(crate) fn all(desktop: &Desktop) -> Result<Vec<(Id, Bounds)>, Error> {
    let conn = desktop.conn();
    let tree = conn.query_tree(desktop.root).map_err(lost)?;
    let mut found = Vec::new();
    for id in tree.reply().map_err(lost)?.children {
        let kind = conn.get_window_attributes(id).map_err(lost)?;
        let loose = there(kind.reply())?.is_some_and(|kind| kind.override_redirect);
        if loose
            && is_one(desktop, id)?
            && let Some(placed) = stacking::look(desktop, id)?
            && placed.viewable
        {
            found.push((id, placed.outer));
        }
    }
    Ok(found)
}

/// The atom of `name`, made where `make` says so, or none where no program
/// has made it on this server.
fn atom(desktop: &Desktop, name: &str, make: bool) -> Result<Atom, Error> {
    let asked = desktop.conn().intern_atom(!make, name.as_bytes());
    Ok(asked.map_err(lost)?.reply().map_err(lost)?.atom)
}

/// Unmaps every overlay of a drawing on the display, of this offhand and of
/// any other, for the question in the window `question`, which is about to be
/// mapped: so nothing an agent drew shows beside it from its first moment,
/// whatever the program that drew it does then. Each is found among the
/// windows of the root, where every overlay is and which no window manager
/// has to list, and has the question written on it. The root has it written
/// on it first, with every other question that is open (`note`), for a
/// drawing that is made from now on and for one whose question closes while
/// another shows (`asking`).
pub(crate) fn hide_drawings(desktop: &Desktop, question: Id) -> Result<(), Error> {
    let conn = desktop.conn();
    let (mark, asked) = (atom(desktop, MARK, true)?, atom(desktop, ASKED, true)?);
    let (window, replace) = (AtomEnum::WINDOW, PropMode::REPLACE);
    note(desktop, asked, question)?;
    let tree = conn.query_tree(desktop.root).map_err(lost)?;
    // All are asked before any is answered: one trip to the server.
    let mut marks = Vec::new();
    for id in tree.reply().map_err(lost)?.children {
        let marked = conn.get_property(false, id, mark, AtomEnum::CARDINAL, 0, 1);
        marks.push((id, marked.map_err(lost)?));
    }
    for (id, marked) in marks {
        // One that closed meanwhile carries none, and goes on closing.
        let kind = there(marked.reply())?.and_then(|read| read.value32()?.next());
        if kind == Some(Kind::Drawing as u32) {
            let written = conn.change_property32(replace, id, asked, window, &[question]);
            written.map_err(lost)?.ignore_error();
            conn.unmap_window(id).map_err(lost)?.ignore_error();
        }
    }
    conn.sync().map_err(lost)
}

/// Writes on the root the questions that are open: those it names that carry
/// the mark of a question still, and `question` (`drawn_rules::noted`).
fn note(desktop: &Desktop, asked: Atom, question: Id) -> Result<(), Error> {
    let conn = desktop.conn();
    let open = atom(desktop, crate::dialog::MARK, true)?;
    // The server takes no request of another program from the read to the
    // writing: a question that opens meanwhile is not written over.
    let _still = Still::hold(desktop)?;
    let named = asking(desktop)?;
    // All are asked before any is answered: one trip to the server.
    let mut marks = Vec::new();
    for id in &named {
        let marked = conn.get_property(false, *id, open, AtomEnum::ANY, 0, 1);
        marks.push(marked.map_err(lost)?);
    }
    let mut was = Vec::new();
    for (id, marked) in named.into_iter().zip(marks) {
        // A question that is gone carries no mark.
        let marked = there(marked.reply())?;
        was.push((id, marked.is_some_and(|read| read.type_ != x11rb::NONE)));
    }
    let all = noted(&was, question);
    let said = conn.change_property32(
        PropMode::REPLACE,
        desktop.root,
        asked,
        AtomEnum::WINDOW,
        &all,
    );
    said.map_err(lost)?.ignore_error();
    Ok(())
}

/// The windows of the questions that unmapped the drawings and were open
/// when the last of them did, as that one wrote them on the root (`note`).
/// Any of them may be gone since.
pub(crate) fn asking(desktop: &Desktop) -> Result<Vec<Id>, Error> {
    let asked = atom(desktop, ASKED, false)?;
    if asked == x11rb::NONE {
        return Ok(Vec::new());
    }
    let said = desktop.property(desktop.root, asked, NOTED)?;
    let named = said.as_ref().and_then(GetPropertyReply::value32);
    Ok(named.map(Iterator::collect).unwrap_or_default())
}

/// What questions did to the overlays `ids`: whether one unmapped any of them
/// (`hide_drawings`), and whether one that did shows still. That is asked of
/// the question's own window, so it holds under any window manager.
pub(crate) fn hid(desktop: &Desktop, ids: &[Id]) -> Result<(bool, bool), Error> {
    let conn = desktop.conn();
    let asked = atom(desktop, ASKED, false)?;
    let question = atom(desktop, crate::dialog::MARK, false)?;
    if asked == x11rb::NONE || question == x11rb::NONE {
        return Ok((false, false));
    }
    let mut written = Vec::new();
    for id in ids {
        let by = conn.get_property(false, *id, asked, AtomEnum::WINDOW, 0, 1);
        written.push(by.map_err(lost)?);
    }
    let mut marks = Vec::new();
    for by in written {
        let by = there(by.reply())?.and_then(|read| read.value32()?.next());
        if let Some(by) = by {
            let marked = conn.get_property(false, by, question, AtomEnum::ANY, 0, 1);
            marks.push(marked.map_err(lost)?);
        }
    }
    let hid = !marks.is_empty();
    let mut shows = false;
    for marked in marks {
        // A question that is gone carries no mark.
        let marked = there(marked.reply())?;
        shows |= marked.is_some_and(|read| read.type_ != x11rb::NONE);
    }
    Ok((hid, shows))
}

/// Maps the overlays `ids`, as ones that no question unmapped.
pub(crate) fn show(desktop: &Desktop, ids: &[Id]) -> Result<(), Error> {
    let conn = desktop.conn();
    let asked = atom(desktop, ASKED, true)?;
    for id in ids {
        conn.delete_property(*id, asked).map_err(lost)?;
        conn.map_window(*id).map_err(lost)?;
    }
    Ok(())
}

/// Overlays that are out of the way of a picture until this is dropped.
pub(crate) struct Aside<'a> {
    desktop: &'a Desktop,
    away: Vec<Id>,
}

impl<'a> Aside<'a> {
    /// Unmaps those that lie over `area`, and waits until what is under them
    /// had its time to draw itself. It waits for nothing where there is none.
    pub(crate) fn of(desktop: &'a Desktop, area: Bounds) -> Result<Self, Error> {
        let mut aside = Self {
            desktop,
            away: Vec::new(),
        };
        for (id, place) in all(desktop)? {
            if overlap(place, area).is_some() {
                desktop.conn().unmap_window(id).map_err(lost)?;
                aside.away.push(id);
            }
        }
        if !aside.away.is_empty() {
            desktop.conn().sync().map_err(lost)?;
            sleep(DRAWS);
        }
        Ok(aside)
    }
}

impl Drop for Aside<'_> {
    fn drop(&mut self) {
        for id in &self.away {
            // One that is gone by now, or a server that is, has none to show.
            _ = self.desktop.conn().map_window(*id);
        }
        _ = self.desktop.conn().flush();
    }
}
