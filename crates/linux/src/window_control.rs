//! One window as a whole on X11: whether it is minimized or maximized,
//! where it is, whether it is in front, and the requests that change those.
//!
//! The window manager places, folds and fronts the windows it manages, so
//! a change is asked of it, in the messages that EWMH and ICCCM define, and
//! never forced past it. A message goes to the root window, where the
//! window manager listens; the server takes it at once and no app is waited
//! on. The window is then read every `LOOK` until it shows what was asked
//! and `STEADY` reads in a row have given it the same, or it has stopped
//! changing without that (`Still`), or the wait is over, and what is read
//! then is the answer: never what was asked. A window manager moves a
//! window it brings back in steps and gives it the front on its own time,
//! so one read that shows the change may be of a window still on its way.
//!
//! Which window manager there is, and what it does, is read each time from
//! the root window: `_NET_SUPPORTING_WM_CHECK` names a window of its own
//! that names itself the same way while it runs, and `_NET_SUPPORTED` lists
//! the messages it takes. A request it does not list is `unsupported`, and
//! nothing is asked.
//!
//! What each request is (`window_request` lays them out), and what it
//! leaves alone:
//! - A move and a resize are `_NET_MOVERESIZE_WINDOW`. The point of a
//!   line is where the window's own corner goes, inside the frame, as the
//!   list of windows gives it. It is asked in the window's own gravity
//!   (`window_gravity`), and once more, as far past the place as the window
//!   stopped short of it, when it comes to rest elsewhere (`past`). Neither
//!   raises nor activates the window. Where no window manager runs, the window is placed with
//!   `ConfigureWindow` on itself, which the server does at once.
//! - Minimize is ICCCM's `WM_CHANGE_STATE` to `IconicState`. A window in
//!   front that is minimized hands the front on, as the window manager
//!   does for the person's own.
//! - The restore of a window that is neither, but is rolled up into its
//!   title bar, removes `_NET_WM_STATE_SHADED`.
//! - Maximize, and the restore of a maximized window, add and remove
//!   `_NET_WM_STATE_MAXIMIZED_VERT` and `_HORZ` (`_NET_WM_STATE`). Whether a
//!   window manager brings a window it maximizes forward is its own; core
//!   asks for it on the person's desktop only of a window in front.
//! - The restore of a minimized window is never asked. ICCCM names mapping
//!   the window as the request to leave `IconicState`, and a window
//!   manager may give a window that is mapped the front and the keyboard,
//!   as openbox does. The platform says so (`restore_takes_front`) and
//!   core then asks for no such restore on the person's desktop; one that
//!   comes all the same, of a window minimized after core looked at it, is
//!   `refused` here with nothing asked, and the answer names
//!   `window front`.
//! - The front is `_NET_ACTIVE_WINDOW` from a tool acting for the person
//!   (source 2), asked of a minimized window too: openbox brings it back,
//!   maximized if it was, and in front. For `window front` and
//!   `window restore`, a window on
//!   another workspace of the person's (`_NET_WM_DESKTOP` is not
//!   `_NET_CURRENT_DESKTOP`) is `refused` and nothing is asked, since a
//!   window manager brings such a window forward by switching the person
//!   to that workspace. A move, a resize and a minimize are asked there as
//!   anywhere. No key is pressed here: the key of `drive.front_tap` is core's.
//!
//! With no window manager, minimize, maximize, the restore of a maximized
//! window (and of one that reads as minimized) and the front are
//! `unsupported`: nothing then keeps a window folded or full, nor says
//! which is in front.
//!
//! The state is read from the window (`window_state`): one that is on
//! another workspace or rolled up into its title bar is not minimized for
//! that. It is in front while `_NET_ACTIVE_WINDOW` on the root names it or a
//! dialog of it (`leads`). The rectangle is the one the list of windows
//! gives. A rolled-up window is moved, resized and minimized as any other,
//! and openbox unrolls it for `window front`.
//!
//! No request can be taken back: a window manager that is stopped finds it
//! when it runs again, and core says so in the answer of a line whose change
//! is not there.
//!
//! What ran, on windows of the tests' own (`window_control_tests`,
//! `window_control_wm_tests`): under Xvfb with no window manager, a move
//! and a resize, also of a window in a border, and the refusals; under
//! Xvfb with openbox 3.6.1, all six changes, the refusals on another
//! workspace, and what takes the front. Both ran in WSL, and the display
//! step of the Linux CI job runs the same tests. No other window manager,
//! no XWayland and no real desktop.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::WindowChange;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::window_still::Still;
use offhand_core::platform::{Placed, WindowState};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask,
    Window as Id,
};

use crate::platform::{gone, leads};
use crate::stacking;
use crate::window_gravity::{Framed, framed};
use crate::window_request::{
    Atoms, Manager, Request, STEADY, Sent, elsewhere, manager, request, sent, settled, steady,
};
use crate::window_state::marks;
use crate::x11::{Desktop, lost, there};

/// How long the wait between two reads of a window that was asked to
/// change is.
const LOOK: Duration = Duration::from_millis(5);
// An answer is of a window that read the same for longer than the steps a
// window manager moves it in are apart (see `STEADY`).
const _: () = assert!(LOOK.saturating_mul(STEADY).as_millis() >= 100);
/// How much of `_NET_SUPPORTED` and `_NET_WM_STATE` is read, in atoms.
const ATOMS_MOST: u32 = 1024;

/// The 32-bit numbers of `property` of `window`. None when the window is
/// gone; empty when it has no such property.
fn numbers(desktop: &Desktop, window: Id, property: Atom) -> Result<Option<Vec<u32>>, Error> {
    let read = desktop.property(window, property, ATOMS_MOST)?;
    Ok(read.map(|read| read.value32().map(Iterator::collect).unwrap_or_default()))
}

/// The first 32-bit number of `property` of `window`, when it has one.
fn first(desktop: &Desktop, window: Id, property: Atom) -> Result<Option<u32>, Error> {
    let read = numbers(desktop, window, property)?;
    Ok(read.and_then(|numbers| numbers.first().copied()))
}

/// How far from its place, in points across and down, a window that took no
/// move may be to be asked once more (`past`): the frames of window
/// managers are narrower.
const NEAR: u32 = 64;

/// Whether the frame around `id` shows, or `id` itself in no frame.
fn frame_shows(desktop: &Desktop, id: Id) -> Result<bool, Error> {
    let conn = desktop.conn();
    let mut at = id;
    loop {
        let Some(tree) = there(conn.query_tree(at).map_err(lost)?.reply())? else {
            return Ok(false);
        };
        if tree.parent == desktop.root || tree.parent == x11rb::NONE {
            return Ok(stacking::look(desktop, at)?.is_some_and(|frame| frame.viewable));
        }
        at = tree.parent;
    }
}

/// `id` as it is right now under a window manager that `hides`
/// (`window_state`), and whether it is rolled up. None when it is gone.
fn read(
    desktop: &Desktop,
    atoms: &Atoms,
    id: Id,
    hides: bool,
) -> Result<Option<(Placed, bool)>, Error> {
    let Some(looked) = stacking::look(desktop, id)? else {
        return Ok(None);
    };
    let Some(ewmh) = numbers(desktop, id, atoms._NET_WM_STATE)? else {
        return Ok(None);
    };
    let wm_state = first(desktop, id, atoms.WM_STATE)?;
    let active = first(desktop, desktop.root, atoms._NET_ACTIVE_WINDOW)?;
    let marks = marks(wm_state, &ewmh, atoms);
    let shows = marks.rolled && marks.folded(hides) && frame_shows(desktop, id)?;
    let placed = Placed {
        state: marks.state(hides, shows),
        bounds: looked.inner,
        front: match active {
            Some(active) => active == id || leads(desktop, active, id)?,
            None => false,
        },
    };
    Ok(Some((placed, marks.rolled)))
}

/// Where to ask for a window once more that was to come to `aim` and stopped
/// elsewhere, or None: as far past the place as it stopped short of it. A window manager may count the frame otherwise than ICCCM
/// does, put a frame around the window and say nothing of it, or take the
/// window to be where it was asked to and not where it is, and then takes no
/// request for that place. One that took nothing and is far from its place is
/// not asked again: its window manager moves no window, or has not run yet.
fn past((x, y): (i32, i32), was: &Placed, now: &Placed) -> Option<(i32, i32)> {
    if now.state != WindowState::Normal || (now.bounds.x, now.bounds.y) == (x, y) {
        return None;
    }
    let (short_x, short_y) = (
        x.saturating_sub(now.bounds.x),
        y.saturating_sub(now.bounds.y),
    );
    let near = short_x.unsigned_abs().max(short_y.unsigned_abs()) <= NEAR;
    (near || now.bounds != was.bounds)
        .then(|| (x.saturating_add(short_x), y.saturating_add(short_y)))
}

/// The error for a window that is still rolled up after it was asked not
/// to be.
fn still_rolled() -> Error {
    Error::new(
        ErrorCode::Refused,
        "the session's window is rolled up into its title bar, and the window manager was asked \
         to unroll it and did not; it may still do so, so observe again. `window front` may \
         unroll it",
    )
}

/// The window manager of `desktop`, as it says itself.
fn managed(desktop: &Desktop, atoms: &Atoms) -> Result<Manager, Error> {
    let check = atoms._NET_SUPPORTING_WM_CHECK;
    let named = first(desktop, desktop.root, check)?.filter(|&named| named != x11rb::NONE);
    let itself = match named {
        Some(named) => first(desktop, named, check)?,
        None => None,
    };
    let supported = numbers(desktop, desktop.root, atoms._NET_SUPPORTED)?.unwrap_or_default();
    Ok(manager(named, itself, &supported, atoms))
}

/// What `Platform::window` answers for `id`, which the platform has
/// admitted. `wait` is the longest the window is read for after a request;
/// one that takes none of a change, or a part of it, is answered sooner.
pub(crate) fn arrange(
    desktop: &Desktop,
    id: Id,
    to: Option<WindowChange>,
    wait: Duration,
) -> Result<Placed, Error> {
    let conn = desktop.conn();
    let atoms = Atoms::new(conn).map_err(lost)?.reply().map_err(lost)?;
    let manager = managed(desktop, &atoms)?;
    let now = || read(desktop, &atoms, id, manager.hides)?.ok_or_else(|| gone(id.into()));
    let (was, rolled) = now()?;
    let Some(to) = to else {
        return Ok(was);
    };
    // Before the request is chosen: bringing a window on another workspace
    // forward or mapping it again could switch the person's workspace.
    if matches!(to, WindowChange::Front | WindowChange::Restore) {
        let on = first(desktop, id, atoms._NET_WM_DESKTOP)?;
        let current = first(desktop, desktop.root, atoms._NET_CURRENT_DESKTOP)?;
        if elsewhere(on, current) {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "the session's window is on another workspace than the one the person is \
                     shown, and the window manager could bring it forward for `window {to}` by \
                     switching the person's workspace, which offhand does not do. Nothing was \
                     asked; the person can bring the window to their workspace"
                ),
            ));
        }
    }
    let unrolls = to == WindowChange::Restore && was.state == WindowState::Normal && rolled;
    let request = match request(to, &was, manager)? {
        None if unrolls && manager.rolls => Request::Unroll,
        None => return Ok(was),
        Some(request) => request,
    };
    let framed = frame(desktop, &atoms, id)?;
    // Where its corner is to be after the change. A resize leaves it, and
    // names it where the window's gravity would leave another point.
    let (request, aim) = match (request, to) {
        (_, WindowChange::Move { x, y }) => (request, Some((x, y))),
        (
            Request::Place {
                size,
                managed: true,
                ..
            },
            _,
        ) if !framed.keeps_corner() => {
            let (at, managed) = (Some((was.bounds.x, was.bounds.y)), true);
            (Request::Place { at, size, managed }, at)
        }
        _ => (request, None),
    };
    ask(desktop, &atoms, id, request, framed)?;
    let asked = Instant::now();
    let mut still = Still::new(was, asked);
    // The read before this one, and how many in a row gave the same.
    let (mut last, mut same) = (None, 0);
    let mut again = manager.runs;
    loop {
        let (now, rolled) = now()?;
        same = steady(last.as_ref(), &now, same);
        last = Some(now);
        let at = Instant::now();
        let next = aim.and_then(|aim| past(aim, &was, &now)).filter(|_| again);
        if settled(to, &was, &now, same) && !(unrolls && rolled) && next.is_none() {
            return Ok(now);
        }
        let over = at.duration_since(asked) >= wait;
        if over || still.stopped(now, at) {
            if unrolls && rolled {
                return Err(still_rolled());
            }
            let Some(place) = next.filter(|_| !over) else {
                return Ok(now);
            };
            again = false;
            let request = Request::Place {
                at: Some(place),
                size: None,
                managed: true,
            };
            ask(desktop, &atoms, id, request, framed)?;
            still = Still::new(now, at);
        }
        sleep(LOOK);
    }
}

/// How `id` is framed, and its gravity.
fn frame(desktop: &Desktop, atoms: &Atoms, id: Id) -> Result<Framed, Error> {
    let hints = numbers(desktop, id, AtomEnum::WM_NORMAL_HINTS.into())?;
    let extents = numbers(desktop, id, atoms._NET_FRAME_EXTENTS)?;
    Ok(framed(
        &hints.unwrap_or_default(),
        &extents.unwrap_or_default(),
    ))
}

/// Hands `request` for `id` to the server, which takes it at once.
fn ask(
    desktop: &Desktop,
    atoms: &Atoms,
    id: Id,
    request: Request,
    framed: Framed,
) -> Result<(), Error> {
    let conn = desktop.conn();
    let sent = match sent(request, atoms, framed) {
        Sent::Message(kind, data) => {
            let event = ClientMessageEvent::new(32, id, kind, data);
            let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
            conn.send_event(false, desktop.root, mask, event)
        }
        Sent::Configure { at, size } => {
            let mut changes = ConfigureWindowAux::new();
            if let Some(at) = at {
                changes = configured_at(desktop, id, at, changes)?;
            }
            if let Some((width, height)) = size {
                changes = changes.width(width).height(height);
            }
            conn.configure_window(id, &changes)
        }
    };
    let taken = sent.map_err(lost)?.check();
    taken.map_err(|error| {
        Error::new(
            ErrorCode::Io,
            format!("the X server did not take the request to change the window: {error}"),
        )
    })?;
    conn.flush().map_err(lost)
}

/// `changes` with the place that puts the corner of `id` at `at` on the
/// root window. `ConfigureWindow` takes a place in the window's parent, of
/// its border's corner, so the window is moved by as much as its own
/// corner is to go.
fn configured_at(
    desktop: &Desktop,
    id: Id,
    (x, y): (i32, i32),
    changes: ConfigureWindowAux,
) -> Result<ConfigureWindowAux, Error> {
    let conn = desktop.conn();
    let size = there(conn.get_geometry(id).map_err(lost)?.reply())?;
    let looked = stacking::look(desktop, id)?;
    let (Some(size), Some(looked)) = (size, looked) else {
        return Err(gone(id.into()));
    };
    let to =
        |parent: i16, now: i32, wanted: i32| i64::from(parent) + i64::from(wanted) - i64::from(now);
    let fits = |at: i64| i32::try_from(at).ok().filter(|_| i16::try_from(at).is_ok());
    let (Some(new_x), Some(new_y)) = (
        fits(to(size.x, looked.inner.x, x)),
        fits(to(size.y, looked.inner.y, y)),
    ) else {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "X11 places a window within 32,768 points of its parent's corner, and that place is \
             further. Nothing was asked",
        ));
    };
    Ok(changes.x(new_x).y(new_y))
}
