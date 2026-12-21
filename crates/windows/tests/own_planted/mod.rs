//! A modifier key that an app takes as held, for the tests of the look
//! that comes before every post on a desktop of offhand's own.
//!
//! No test may hold a key for the person, and no input is sent. The calling
//! thread, which is on the app's desktop, shares the input of the app's
//! thread and sets the key down in the key state they then have in common.
//! Windows keeps that state for as long as the share lasts: once it is let
//! go, the app is given the keyboard's own state.

use offhand_core::platform::WindowHandle;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

/// The modifiers a test plants: its name, and the code that stands for
/// both sides with the code of its left key.
pub const MODIFIERS: [(&str, [usize; 2]); 3] = [
    ("ctrl", [0x11, 0xA2]),
    ("alt", [0x12, 0xA4]),
    ("shift", [0x10, 0xA0]),
];

/// The calling thread and the one it shares input with, until dropped.
pub struct Planted(u32, u32);

/// Sets `keys` down in the key state of the thread of `window`, for as
/// long as what it returns lives.
pub fn plant(window: WindowHandle, keys: [usize; 2]) -> Planted {
    let window = HWND(window.0 as *mut std::ffi::c_void);
    // SAFETY: each call takes its arguments by value, and `state` is the
    // 256 bytes the two that read and write a key state need.
    unsafe {
        let (me, thread) = (GetCurrentThreadId(), GetWindowThreadProcessId(window, None));
        let shared = AttachThreadInput(me, thread, true).as_bool();
        assert!(shared, "the app's thread shares its input");
        let planted = Planted(me, thread);
        let mut state = [0u8; 256];
        GetKeyboardState(&mut state).expect("the key state is read");
        for key in keys {
            state[key] |= 0x80;
        }
        SetKeyboardState(&state).expect("the key state is set");
        planted
    }
}

impl Drop for Planted {
    fn drop(&mut self) {
        // SAFETY: the call takes its arguments by value.
        let let_go = unsafe { AttachThreadInput(self.0, self.1, false) };
        assert!(let_go.as_bool(), "the share is let go");
    }
}
