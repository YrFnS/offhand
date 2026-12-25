//! The parts of a posted drag: the left button goes down in the innermost
//! window at the point where it starts, and every move and the release go
//! to the window that has the mouse from then on. That is the one the app
//! says it captured the mouse for (`GetGUIThreadInfo`), as Windows hands
//! the messages of a real mouse out, and else the one the button went
//! down in. Their points are of that window's client area, or outside it.
//!
//! No modifier is looked for after the press (`plain`): each look takes
//! the mouse from the app that captured it, and a release must go out.
//!
//! A drag that is to drop nothing goes back to where it began before the
//! button comes up off the screen: some apps drop on what the last move was
//! over, wherever the button comes up. Some work that out a moment after the
//! move, as a page does that waits for its next frame, so the button comes
//! up `CATCHES_UP` later: with both posted at once such a page dropped on
//! what was at the end, 5 times of 5. After 100 ms a page busy for 150 of
//! every 170 ms still did, 8 times of 12, and after 500 ms none did.

use std::cell::Cell;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::actions::Modifiers;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{DragPart, Menu};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetWindowThreadProcessId, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
};

use super::click::{LEFT_DOWN, innermost, is_menu, is_wpf, on_the_frame, place_in, screen};
use super::{Message, error, held, put, queued, send};
use crate::platform::menu::{thread_of, told};

/// How long an app is given to act on the move back before the button comes
/// up.
// Fixed: it is waited only when a drag was cut short, by the person's stop
// for one, which is not to take longer. An app that takes longer drops where
// the drag had got to.
const CATCHES_UP: Duration = Duration::from_millis(500);

/// The window a drag's button went down in and the thread that made it,
/// which tells it from a later window with the same handle.
pub(crate) type Pressed = (HWND, u32);

/// The thread that made `window`, 0 for a handle that names none.
pub(super) fn maker(window: HWND) -> u32 {
    // SAFETY: the call takes the handle by value, whatever it names.
    unsafe { GetWindowThreadProcessId(window, None) }
}

/// Queues `part` of a drag at the screen point (`x`, `y`) for `window` or
/// a window inside it. `pressed` keeps the window the button went down in,
/// from the press to the release, which goes to that one even when it has
/// left `window` since. `refused` for a release while a menu is open, which
/// leaves the button down: `DragPart::LetGo` is then owed.
pub(super) fn post(
    window: HWND,
    (x, y): (i32, i32),
    part: DragPart,
    pressed: &Cell<Pressed>,
) -> Result<(), Error> {
    if part == DragPart::Press {
        let (to, message) = press(window, (x, y))?;
        queued(window, to, (&[message], Modifiers::default()), || Ok(()))?;
        pressed.set((to, maker(to)));
        return Ok(());
    }
    let ends = part != DragPart::Move;
    let (down, thread) = pressed.get();
    let taker = taker(window, down);
    let left = taker.is_invalid();
    let to = if left && ends { down } else { taker };
    let mut point = POINT { x, y };
    // SAFETY: the pointer is to a local the call fills, and a handle that
    // names no window makes it fail.
    let there = is_menu(to) || unsafe { ScreenToClient(to, &raw mut point) }.as_bool();
    if to.is_invalid() || maker(down) != thread || !there {
        return Err(error(
            ErrorCode::StaleRef,
            "the window a drag pressed the button in is gone; observe again",
        ));
    }
    let menu = told(false, thread_of(to).unwrap_or_default().flags.0);
    let mut messages = told_as(part, menu, point)?;
    // Nothing but the release goes to a window that has left the session's.
    messages.retain(|message| !left || message.0 == WM_LBUTTONUP);
    for (earlier, message) in messages.iter().enumerate() {
        if earlier > 0 {
            sleep(CATCHES_UP);
        }
        send(&[*message], |message| put(window, to, message))?;
    }
    if ends {
        pressed.set(Pressed::default());
    }
    Ok(())
}

/// The messages the window is sent for `part` at `point`, while `menu` is
/// open in its app. A menu that opened since the press would take the
/// release, at any point of its own as a choice, so that one is `refused`.
/// A letting go is the move back to `point`, and the release at a point that
/// no display shows, which no menu takes as a choice.
pub(super) fn told_as(part: DragPart, menu: Menu, point: POINT) -> Result<Vec<Message>, Error> {
    let moved = (WM_MOUSEMOVE, LEFT_DOWN, screen(point));
    let up = |point| (WM_LBUTTONUP, 0, screen(point));
    let nowhere = POINT {
        x: i16::MIN.into(),
        y: i16::MIN.into(),
    };
    match (part, menu) {
        (DragPart::Press | DragPart::Move, _) => Ok(vec![moved]),
        (DragPart::Release, Menu::Closed) => Ok(vec![up(point)]),
        (DragPart::Release, Menu::Itself | Menu::Over | Menu::Keys) => Err(error(
            ErrorCode::Refused,
            "a menu opened before the button went up, which would choose from it. Observe again",
        )),
        (DragPart::LetGo, _) => Ok(vec![moved, up(nowhere)]),
    }
}

/// The window a drag presses the button in at the screen point (`x`, `y`),
/// and the message.
fn press(window: HWND, (x, y): (i32, i32)) -> Result<(HWND, Message), Error> {
    let at = innermost(window, x, y)?;
    // The moves would arrive with the button up: WPF reads the button from
    // the keyboard's state, which nothing posted changes.
    if is_wpf(at) {
        return Err(error(
            ErrorCode::Unsupported,
            "a WPF app, as this is, takes no posted drag. Nothing was posted. `set` moves a \
             slider, and `scroll` a list",
        ));
    }
    let place = place_in(at, x, y).ok_or_else(|| on_the_frame(x, y))?;
    Ok((at, (WM_LBUTTONDOWN, LEFT_DOWN, place)))
}

/// The window that has the mouse since the button went down in `pressed`:
/// the one its thread captured the mouse for, or else `pressed`. A null
/// handle when neither is `window` or inside it.
fn taker(window: HWND, pressed: HWND) -> HWND {
    let captured = thread_of(pressed).unwrap_or_default().hwndCapture;
    // SAFETY: a handle that names no window makes the call return null.
    let inside = |at: &HWND| held(unsafe { GetAncestor(*at, GA_ROOT) }, window);
    let found = [captured, pressed].into_iter().find(inside);
    found.unwrap_or_default()
}
