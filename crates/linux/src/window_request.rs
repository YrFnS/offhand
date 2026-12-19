//! What is asked of an X11 window manager for each change of a window,
//! and how its answers are read: the rules of `window_control` that need
//! no server, laid out here so that tests can hold them to EWMH and ICCCM.

use offhand_core::actions::WindowChange;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Placed, WindowState};
use x11rb::protocol::xproto::Atom;

x11rb::atom_manager! {
    /// The names a change of a window is asked and read back with.
    pub(crate) Atoms: AtomsCookie {
        _NET_SUPPORTING_WM_CHECK,
        _NET_SUPPORTED,
        _NET_MOVERESIZE_WINDOW,
        _NET_WM_STATE,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_ACTIVE_WINDOW,
        _NET_WM_DESKTOP,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        WM_STATE,
        WM_CHANGE_STATE,
    }
}

/// ICCCM's `IconicState`, in `WM_STATE` and `WM_CHANGE_STATE`.
pub(crate) const ICONIC: u32 = 3;
/// EWMH's source indication of a tool that acts for the person.
pub(crate) const SOURCE_TOOL: u32 = 2;
/// The gravity that places the corner of the window's frame.
pub(crate) const NORTH_WEST_GRAVITY: u32 = 1;
/// The gravity that places the window itself and not its frame.
pub(crate) const STATIC_GRAVITY: u32 = 10;
/// How many reads in a row must give a window the same before the read is
/// the answer. A window manager moves a window it brings back or folds
/// away in steps: openbox was seen to move one every 16 ms for 160 ms, so
/// two reads 5 ms apart agree in the middle of it, and twenty do not.
pub(crate) const STEADY: u32 = 20;
/// `_NET_WM_DESKTOP` of a window shown on every workspace.
const EVERY_DESKTOP: u32 = 0xFFFF_FFFF;

/// What the window manager takes, as it says itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Manager {
    /// A window manager runs.
    pub(crate) runs: bool,
    pub(crate) move_resize: bool,
    pub(crate) maximize: bool,
    pub(crate) front: bool,
}

/// What a window manager says of itself: the window the root names in
/// `_NET_SUPPORTING_WM_CHECK`, what that window names there, and the atoms
/// of `_NET_SUPPORTED`. A window manager runs only while the two windows
/// are one: one that stopped leaves the root naming a window that is gone.
pub(crate) fn manager(
    named: Option<u32>,
    itself: Option<u32>,
    supported: &[Atom],
    atoms: &Atoms,
) -> Manager {
    if named.is_none_or(|named| named == x11rb::NONE) || named != itself {
        return Manager::default();
    }
    let has = |atom: Atom| supported.contains(&atom);
    Manager {
        runs: true,
        move_resize: has(atoms._NET_MOVERESIZE_WINDOW),
        maximize: has(atoms._NET_WM_STATE)
            && has(atoms._NET_WM_STATE_MAXIMIZED_VERT)
            && has(atoms._NET_WM_STATE_MAXIMIZED_HORZ),
        front: has(atoms._NET_ACTIVE_WINDOW),
    }
}

/// What is asked for one change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request {
    /// `_NET_MOVERESIZE_WINDOW` to the window manager, or `ConfigureWindow`
    /// where none runs: a corner, a size, or both.
    Place {
        at: Option<(i32, i32)>,
        size: Option<(u32, u32)>,
        managed: bool,
    },
    /// `WM_CHANGE_STATE` to `IconicState`.
    Iconify,
    /// `_NET_WM_STATE` adding (true) or removing both maximized atoms.
    Maximized(bool),
    /// `_NET_ACTIVE_WINDOW`.
    Front,
}

/// The `unsupported` of a change the window manager does not take.
fn not_taken(change: WindowChange, manager: Manager) -> Error {
    let why = if manager.runs {
        "this desktop's window manager does not say that it takes that request (EWMH \
         _NET_SUPPORTED)"
    } else {
        "no window manager runs on this display, and only a window manager minimizes, maximizes \
         and brings a window to the front"
    };
    Error::new(
        ErrorCode::Unsupported,
        format!("`window {change}` cannot be asked: {why}. Nothing was asked"),
    )
}

/// The `refused` of the restore of a minimized window. ICCCM's request for
/// it is to map the window, and a window manager may give a window that is
/// mapped the front and the keyboard, as openbox does, which only `window
/// front` takes. Core asks for no such restore on the person's desktop
/// (`Platform::restore_takes_front`), so this is the answer for a window
/// that was minimized after core looked at it.
fn back_takes_front() -> Error {
    Error::new(
        ErrorCode::Refused,
        "the session's window is minimized, and the window manager may give a minimized window \
         that is brought back the front and the keyboard, and only `window front` does that; \
         run `window front`, which brings a minimized window back. Nothing was asked",
    )
}

/// The request that makes a window that reads as `was` what `to` asks,
/// of a desktop whose window manager is `manager`. None when nothing is to
/// be asked: the window is so already, or it is minimized or maximized and
/// `to` is for one that is neither (see `Platform::window`). The restore
/// of a minimized window is never asked (`back_takes_front`).
pub(crate) fn request(
    to: WindowChange,
    was: &Placed,
    manager: Manager,
) -> Result<Option<Request>, Error> {
    let normal = was.state == WindowState::Normal;
    let taken = |yes: bool, request: Request| {
        if yes {
            Ok(Some(request))
        } else {
            Err(not_taken(to, manager))
        }
    };
    let place = |at, size| Request::Place {
        at,
        size,
        managed: manager.runs,
    };
    let placed = !manager.runs || manager.move_resize;
    match to {
        // Also of a minimized window: a window manager brings it back.
        WindowChange::Front if was.front => Ok(None),
        WindowChange::Front => taken(manager.front, Request::Front),
        WindowChange::Move { .. } | WindowChange::Resize { .. } if !normal => Ok(None),
        WindowChange::Move { x, y } => taken(placed, place(Some((x, y)), None)),
        WindowChange::Resize { width, height } => taken(placed, place(None, Some((width, height)))),
        WindowChange::Minimize if was.state == WindowState::Minimized => Ok(None),
        WindowChange::Minimize => taken(manager.runs, Request::Iconify),
        WindowChange::Maximize if was.state == WindowState::Maximized => Ok(None),
        WindowChange::Maximize => taken(manager.maximize, Request::Maximized(true)),
        WindowChange::Restore => match was.state {
            WindowState::Normal => Ok(None),
            WindowState::Minimized if manager.runs => Err(back_takes_front()),
            WindowState::Minimized => Err(not_taken(to, manager)),
            WindowState::Maximized => taken(manager.maximize, Request::Maximized(false)),
        },
    }
}

/// How a request reaches the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    /// A client message to the root window, for the window manager: its
    /// type and its five numbers.
    Message(Atom, [u32; 5]),
    /// `ConfigureWindow` on the window itself.
    Configure {
        at: Option<(i32, i32)>,
        size: Option<(u32, u32)>,
    },
}

/// What a window manager is told with a place, for a window it frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Framed {
    /// Whether the window's own gravity is static: its place is then its
    /// own corner's, and otherwise its frame's.
    pub(crate) fixed: bool,
    /// How far the frame's corner is left of and above the window's own.
    pub(crate) left: u32,
    pub(crate) top: u32,
}

/// `Framed` from a window's `WM_NORMAL_HINTS` (ICCCM: the flags first, and
/// the gravity last of eighteen numbers, there when the flag `PWinGravity`
/// is set) and its `_NET_FRAME_EXTENTS` (left, right, top, bottom). A
/// window that has neither is of north-west gravity in no frame.
pub(crate) fn framed(hints: &[u32], extents: &[u32]) -> Framed {
    let gravity = hints.first().is_some_and(|flags| flags & (1 << 9) != 0);
    let width = |at: usize| extents.get(at).copied().unwrap_or(0);
    Framed {
        fixed: gravity && hints.get(17) == Some(&STATIC_GRAVITY),
        left: width(0),
        top: width(2),
    }
}

/// How `request` is sent. `framed` is read for a place asked of a window
/// manager: the place is asked in the window's own gravity, where that is
/// static, and else as the place of its frame's corner, in north-west
/// gravity, which is the gravity of a window that names none. A window
/// manager may keep the place it was asked for as one in the window's own
/// gravity whatever gravity the request named: openbox, asked in static
/// gravity for a window of north-west gravity, put the frame's corner there
/// after the next maximize and restore, and took no request for that place
/// again.
pub(crate) fn sent(request: Request, atoms: &Atoms, framed: Framed) -> Sent {
    match request {
        Request::Place {
            at,
            size,
            managed: true,
        } => {
            let (gravity, left, top) = if framed.fixed {
                (STATIC_GRAVITY, 0, 0)
            } else {
                (NORTH_WEST_GRAVITY, framed.left, framed.top)
            };
            // A signed number of the protocol is carried by its bits.
            let (x, y) = at.map_or((0, 0), |(x, y)| {
                let (x, y) = (
                    x.saturating_sub_unsigned(left),
                    y.saturating_sub_unsigned(top),
                );
                (x.cast_unsigned(), y.cast_unsigned())
            });
            let (width, height) = size.unwrap_or((0, 0));
            let given = |there: bool, flags: u32| if there { flags } else { 0 };
            let flags = gravity
                | given(at.is_some(), 1 << 8 | 1 << 9)
                | given(size.is_some(), 1 << 10 | 1 << 11)
                | SOURCE_TOOL << 12;
            Sent::Message(atoms._NET_MOVERESIZE_WINDOW, [flags, x, y, width, height])
        }
        Request::Place {
            at,
            size,
            managed: false,
        } => Sent::Configure { at, size },
        Request::Iconify => Sent::Message(atoms.WM_CHANGE_STATE, [ICONIC, 0, 0, 0, 0]),
        Request::Maximized(add) => Sent::Message(
            atoms._NET_WM_STATE,
            [
                u32::from(add),
                atoms._NET_WM_STATE_MAXIMIZED_VERT,
                atoms._NET_WM_STATE_MAXIMIZED_HORZ,
                SOURCE_TOOL,
                0,
            ],
        ),
        // The time is CurrentTime, and no window of the asker's is active.
        Request::Front => Sent::Message(atoms._NET_ACTIVE_WINDOW, [SOURCE_TOOL, 0, 0, 0, 0]),
    }
}

/// A window's state from the first number of its `WM_STATE` and the atoms
/// of its `_NET_WM_STATE`.
pub(crate) fn state(wm_state: Option<u32>, ewmh: &[Atom], atoms: &Atoms) -> WindowState {
    let maximized = ewmh.contains(&atoms._NET_WM_STATE_MAXIMIZED_VERT)
        && ewmh.contains(&atoms._NET_WM_STATE_MAXIMIZED_HORZ);
    match (wm_state == Some(ICONIC), maximized) {
        (true, _) => WindowState::Minimized,
        (false, true) => WindowState::Maximized,
        (false, false) => WindowState::Normal,
    }
}

/// Whether a window whose `_NET_WM_DESKTOP` is `window` lies on another
/// workspace than the person's, `current`. A window or a desktop that
/// says nothing of workspaces is on the person's.
pub(crate) fn elsewhere(window: Option<u32>, current: Option<u32>) -> bool {
    match (window, current) {
        (Some(window), Some(current)) => window != EVERY_DESKTOP && window != current,
        (None, _) | (_, None) => false,
    }
}

/// How many reads in a row, `now` counted, have given the window the same
/// as `now`: one more than `same`, the count up to `last`, the read before
/// it, when the two are one in state, rectangle and front, and one when
/// any of the three differs or there was no read before.
pub(crate) fn steady(last: Option<&Placed>, now: &Placed, same: u32) -> u32 {
    if last == Some(now) { same + 1 } else { 1 }
}

/// Whether `now`, read after `to` was asked of a window that read as
/// `was`, is the answer: it shows the change, where the change resizes the
/// window its size has moved too, and the window has stopped changing:
/// `same` reads in a row, this one counted, gave it so, state, rectangle
/// and front. A window manager sets `_NET_WM_STATE` before it resizes the
/// frame, so the atoms alone read a maximized window at its old size; and
/// it moves a window in steps and may give it the front after, so one
/// read shows a window that is still on its way.
pub(crate) fn settled(to: WindowChange, was: &Placed, now: &Placed, same: u32) -> bool {
    let resizes = match to {
        WindowChange::Maximize => was.state != WindowState::Maximized,
        WindowChange::Restore => was.state == WindowState::Maximized,
        WindowChange::Front
        | WindowChange::Move { .. }
        | WindowChange::Resize { .. }
        | WindowChange::Minimize => false,
    };
    now.shows(to) && (!resizes || now.bounds != was.bounds) && same >= STEADY
}
