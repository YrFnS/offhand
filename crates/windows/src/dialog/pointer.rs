//! What the pointer did in the question's window: which button a press or
//! a release was on, and whether the button of the mouse is still down.
//! Whose press it was is `dialog::person`.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::PtInRect;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowRect, IDC_ARROW, IsChild, LoadCursorW, MSG, SM_SWAPBUTTON,
    SetCursor, WM_LBUTTONDOWN, WM_LBUTTONUP,
};

use super::window::Shown;
use super::{Button, Click, person};
use crate::window_list;

impl Shown {
    /// What `message` is to the question, when it is a press or a release
    /// of the left button in its window, `after` the window was shown.
    pub(super) fn click(&self, message: &MSG, after: Duration) -> Option<Click> {
        // First, while this message is the one the thread took last.
        let person = person();
        // A wildcard is right here: the values are the OS's, not our enum.
        let release = match message.message {
            WM_LBUTTONDOWN => false,
            WM_LBUTTONUP => true,
            _ => return None,
        };
        // SAFETY: the call takes both handles by value and only looks.
        let inside = unsafe { IsChild(self.window, message.hwnd) }.as_bool();
        if message.hwnd != self.window && !inside {
            return None;
        }
        // Where the pointer was, on the screen: not what the message says.
        let at = message.pt;
        let holds = |button: HWND| {
            let mut place = RECT::default();
            // SAFETY: the pointers are to locals: the first call fills
            // `place`, and the second reads it.
            unsafe {
                GetWindowRect(button, &raw mut place).is_ok()
                    && PtInRect(&raw const place, at).as_bool()
            }
        };
        let on = if !window_list::shows_at(self.window, at.x, at.y) {
            None
        } else if holds(self.yes) {
            Some(Button::Yes)
        } else if holds(self.no) {
            Some(Button::No)
        } else {
            None
        };
        Some(Click {
            release,
            person,
            on,
            after,
        })
    }
}

/// Whether the button a click is made with is held down at this moment: the
/// left one, or the right one for a person who swapped the two.
pub(super) fn down() -> bool {
    // SAFETY: both calls take a number and no pointer.
    unsafe {
        let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
        let button = if swapped { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(i32::from(button.0)) < 0
    }
}

/// Gives the pointer the shape of an arrow, as it has over a window with
/// buttons.
pub(super) fn arrow() {
    // SAFETY: the shape is Windows' own, by its number, which nothing
    // frees; the second call takes it by value.
    unsafe {
        if let Ok(arrow) = LoadCursorW(None, IDC_ARROW) {
            SetCursor(Some(arrow));
        }
    }
}
