//! One window as a whole: whether it is minimized or maximized, where it
//! is, whether it is in front, and the requests that change those.
//!
//! A request is handed to the window's own thread and not waited on
//! (`ShowWindowAsync`, and `SetWindowPos` with `SWP_ASYNCWINDOWPOS`), so an
//! app that hangs holds nothing up. The window is then read every `LOOK`
//! until it shows what was asked, has stopped changing without that
//! (`Still`) or the wait is over, and what is read then is the answer:
//! never what was asked.
//!
//! What each request is, and what it leaves alone:
//! - A move and a resize are `SetWindowPos` with `SWP_NOACTIVATE` and
//!   `SWP_NOZORDER`: the window stays where it is among the others.
//! - Restore is `SW_SHOWNOACTIVATE`, which does not activate the window.
//!   A window that was minimized while maximized comes back maximized, as
//!   measured on Character Map, so it is asked a second time, which leaves
//!   it neither.
//! - Minimize is `SW_SHOWMINNOACTIVE` for a window that is not in front,
//!   so the window in front stays there, and `SW_MINIMIZE` for the one in
//!   front, which hands the front to the next window as the person's own
//!   minimize does: a minimized window that kept the keyboard would take
//!   what the person types where they cannot see it.
//! - Maximize is `SW_MAXIMIZE`. Windows has no request that maximizes
//!   without activating, and may bring the window forward, so on the
//!   person's desktop core asks for it only of a window in front.
//! - The front is `SetForegroundWindow`, which Windows refuses a process
//!   that is not in front itself unless its input came last. With the
//!   setting `drive.front_tap` on, core then presses one key through
//!   `input`, which the app in front takes, and asks again; off, as it is
//!   by default, core asks once. No thread's input is attached to
//!   another's, and the pointer is not moved. A window of another virtual
//!   desktop is `refused` before anything is asked (`virtual_desktop`).
//!
//! A window is changed whatever its frame offers the person: one with no
//! maximize button is maximized, one with no sizing border resized, when
//! its app takes the request. An app that holds its window to a size shows
//! in what is read back.
//!
//! What ran: move, resize, minimize, maximize and restore on a Character
//! Map on a desktop of offhand's own (`tests/own_window.rs`). On the
//! desktop of GitHub's runner, minimize and then restore of a Character
//! Map, which read as in front afterwards (`tests/window_front.rs`), and
//! the front with `drive.front_tap` on, which a window of a test's own got
//! (`tests/type_cost.rs`). No run says whether that minimize was
//! `SW_MINIMIZE` on a window in front, whether maximize brings a window
//! forward, whether the front is given without the key, or whether the key
//! was what gave it. No run at a person's desk is recorded.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::WindowChange;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::window_still::Still;
use offhand_core::platform::{Placed, WindowState};
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    IsIconic, IsZoomed, PostMessageW, SET_WINDOW_POS_FLAGS, SHOW_WINDOW_CMD, SW_MAXIMIZE,
    SW_MINIMIZE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos,
    ShowWindowAsync, WM_CLOSE,
};

use crate::window_list;

/// How long the wait between two reads of a window that was asked to
/// change is.
const LOOK: Duration = Duration::from_millis(5);

/// What Windows is asked for one change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request {
    /// `ShowWindowAsync` with this command.
    Show(SHOW_WINDOW_CMD),
    /// `SetWindowPos` with this place or this size, whichever the flags
    /// do not tell it to leave.
    Place {
        at: (i32, i32),
        size: (i32, i32),
        flags: SET_WINDOW_POS_FLAGS,
    },
    /// `SetForegroundWindow`.
    Front,
}

/// The request that makes a window that reads as `was` what `to` asks.
/// None when nothing is to be asked: the window is so already, or it is
/// minimized or maximized and `to` is for one that is neither (see
/// `Platform::window`).
pub(crate) fn request(to: WindowChange, was: &Placed) -> Option<Request> {
    let normal = was.state == WindowState::Normal;
    let place = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER;
    let side = |size: u32| i32::try_from(size).unwrap_or(i32::MAX);
    let show =
        |already: WindowState, command| (was.state != already).then_some(Request::Show(command));
    match to {
        WindowChange::Front => {
            (!was.front && was.state != WindowState::Minimized).then_some(Request::Front)
        }
        WindowChange::Move { x, y } => normal.then_some(Request::Place {
            at: (x, y),
            size: (0, 0),
            flags: place | SWP_NOSIZE,
        }),
        WindowChange::Resize { width, height } => normal.then_some(Request::Place {
            at: (0, 0),
            size: (side(width), side(height)),
            flags: place | SWP_NOMOVE,
        }),
        WindowChange::Minimize if was.front => show(WindowState::Minimized, SW_MINIMIZE),
        WindowChange::Minimize => show(WindowState::Minimized, SW_SHOWMINNOACTIVE),
        WindowChange::Maximize => show(WindowState::Maximized, SW_MAXIMIZE),
        WindowChange::Restore => show(WindowState::Normal, SW_SHOWNOACTIVATE),
    }
}

/// `hwnd` as it is right now. A handle that names no window reads as a
/// window of no size that is not in front.
pub(crate) fn read(hwnd: HWND) -> Placed {
    // SAFETY: each call takes the handle by value, and answers false for
    // one that names no window.
    let (minimized, maximized) = unsafe { (IsIconic(hwnd).as_bool(), IsZoomed(hwnd).as_bool()) };
    let state = match (minimized, maximized) {
        (true, _) => WindowState::Minimized,
        (false, true) => WindowState::Maximized,
        (false, false) => WindowState::Normal,
    };
    Placed {
        state,
        bounds: window_list::bounds(hwnd),
        front: window_list::in_front(hwnd),
    }
}

/// What `Platform::window` answers for `hwnd`, which the platform has
/// admitted. `on_own` says that the platform works on a desktop of its
/// own, where no window is in front; `wait` is the longest the window is
/// read for after a request; one whose app takes none of a change, or a part
/// of it, is answered sooner (`Still`).
pub(crate) fn arrange(
    hwnd: HWND,
    to: Option<WindowChange>,
    on_own: bool,
    wait: Duration,
) -> Result<Placed, Error> {
    let was = read(hwnd);
    let Some(to) = to else {
        return Ok(was);
    };
    if on_own && to == WindowChange::Front {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "no window is in front on the agent's own desktop, which takes no input, so none is \
             brought there",
        ));
    }
    let Some(request) = request(to, &was) else {
        return Ok(was);
    };
    if request == Request::Front {
        crate::virtual_desktop::here(hwnd)?;
    }
    if !ask(hwnd, request)? {
        return Ok(read(hwnd));
    }
    let asked = Instant::now();
    let mut still = Still::new(was, asked);
    let mut twice = to == WindowChange::Restore && was.state == WindowState::Minimized;
    loop {
        let now = read(hwnd);
        let at = Instant::now();
        if now.shows(to) || at.duration_since(asked) >= wait || still.stopped(now, at) {
            return Ok(now);
        }
        // Back from minimized, and maximized as it was before that.
        if twice && now.state == WindowState::Maximized {
            twice = false;
            ask(hwnd, request)?;
        }
        sleep(LOOK);
    }
}

/// Asks `hwnd`, which the platform has admitted, to close: `WM_CLOSE`, which
/// the button in its corner ends in too. It is posted, so an app that hangs
/// holds nothing up. A window that is disabled, as one is behind a dialog of
/// its own, gives the person no button to press, and its app expects none.
pub(crate) fn close(hwnd: HWND) -> Result<(), Error> {
    // SAFETY: the call takes the handle by value.
    if !unsafe { IsWindowEnabled(hwnd) }.as_bool() {
        return Err(Error::new(
            ErrorCode::Refused,
            "the window is disabled, as it is behind a dialog of its app; answer that first. It \
             was not asked to close",
        ));
    }
    // SAFETY: the call takes its arguments by value; a handle that names no
    // window makes it fail.
    let posted = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    posted.map_err(failed)
}

fn failed(error: windows::core::Error) -> Error {
    let why = if error.code() == E_ACCESSDENIED {
        "Windows denied access to it; if its app runs as administrator, run offhand as \
         administrator too"
            .to_owned()
    } else {
        error.message()
    };
    Error::new(
        ErrorCode::Io,
        format!("Windows did not take the request to change the window: {why}"),
    )
}

/// Hands `request` to Windows. False when Windows said at once that it
/// will not do it, which only a request for the front is answered with.
fn ask(hwnd: HWND, request: Request) -> Result<bool, Error> {
    match request {
        Request::Show(command) => {
            // SAFETY: the call takes the handle and the command by value,
            // posts the request to the window's thread and returns.
            let begun = unsafe { ShowWindowAsync(hwnd, command) }.as_bool();
            if begun {
                Ok(true)
            } else {
                Err(failed(windows::core::Error::from_thread()))
            }
        }
        Request::Place { at, size, flags } => {
            // SAFETY: the call takes every argument by value; no window is
            // named to place this one after, which the flags say to skip.
            let placed = unsafe { SetWindowPos(hwnd, None, at.0, at.1, size.0, size.1, flags) };
            placed.map(|()| true).map_err(failed)
        }
        // SAFETY: the call takes the handle by value. It moves no pointer
        // and attaches no thread's input to another's.
        Request::Front => Ok(unsafe { SetForegroundWindow(hwnd) }.as_bool()),
    }
}
