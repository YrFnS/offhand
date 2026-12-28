//! Mouse Keys, the setting of Windows that lets the number pad stand in
//! for the mouse: with it on, the 5 of the number pad makes Windows itself
//! click. A key that a program posts is injected input; whether the click
//! Windows makes of it reaches a window as the mouse of the machine is
//! what this asks. If it did, a program could say yes by a key.
//!
//! The one test is for GitHub's runner only. It turns Mouse Keys on for the
//! session and puts the setting back when it ends, however it ends; it
//! moves the pointer, posts the key, which a window in front may take as
//! typed, and shows offhand's question on the real desktop. Never run it
//! on a computer someone is using. Run it by hand with
//! `cargo test -p offhand-windows --lib mouse_keys -- --ignored --nocapture`.

use std::ffi::c_void;
use std::sync::PoisonError;
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use offhand_core::platform::Answer;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::MOUSEKEYS;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, SendInput, VIRTUAL_KEY, VK_CLEAR, VK_NUMLOCK, VK_NUMPAD5,
};
use windows::Win32::UI::Input::{GetCurrentInputMessageSource, INPUT_MESSAGE_SOURCE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetDlgItem, IDOK, MKF_AVAILABLE, MKF_LEFTBUTTONSEL,
    MKF_MOUSEKEYSON, MKF_REPLACENUMBERS, MKF_RIGHTBUTTONSEL, SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS,
    SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetCursorPos,
    SystemParametersInfoW, WM_LBUTTONDOWN, WM_LBUTTONUP, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

use super::shown_tests::{place, question_there};
use super::window::EX_STYLE;
use crate::dialog::{CLASS, INPUT as FROM_INPUT, class, next, real};
use crate::own_desktop_tests::ALONE;
use crate::window_list;

/// Reads or sets the setting of Mouse Keys for this session, and writes
/// it to no file.
fn setting(action: SYSTEM_PARAMETERS_INFO_ACTION, keys: &mut MOUSEKEYS) -> Result<(), String> {
    keys.cbSize = size_of::<MOUSEKEYS>() as u32;
    let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    let about = Some(std::ptr::from_mut(keys).cast::<c_void>());
    // SAFETY: the pointer and the size are those of `keys`, which the call
    // reads or fills.
    unsafe { SystemParametersInfoW(action, keys.cbSize, about, none) }
        .map_err(|error| error.message())
}

/// Mouse Keys turned on. Dropping it puts back what was set before, on
/// every way out of the test, a failed check included.
struct MouseKeys(MOUSEKEYS);

impl Drop for MouseKeys {
    fn drop(&mut self) {
        if let Err(why) = setting(SPI_SETMOUSEKEYS, &mut self.0) {
            println!("NOT PUT BACK: the setting of Mouse Keys as it was: {why}");
        }
    }
}

impl MouseKeys {
    /// Turns it on so that the number pad is the mouse as Num Lock stands,
    /// and the 5 clicks the left button.
    fn turn_on() -> Result<Self, String> {
        let mut was = MOUSEKEYS::default();
        setting(SPI_GETMOUSEKEYS, &mut was)?;
        // SAFETY: the call takes a key code by value.
        let num_lock = unsafe { GetKeyState(i32::from(VK_NUMLOCK.0)) } & 1 != 0;
        let mut on = was;
        on.dwFlags |= MKF_MOUSEKEYSON | MKF_AVAILABLE | MKF_LEFTBUTTONSEL;
        on.dwFlags &= !(MKF_RIGHTBUTTONSEL | MKF_REPLACENUMBERS);
        if num_lock {
            on.dwFlags |= MKF_REPLACENUMBERS;
        }
        // From here on dropping `guard` puts `was` back.
        let guard = Self(was);
        setting(SPI_SETMOUSEKEYS, &mut on)?;
        let mut now = MOUSEKEYS::default();
        setting(SPI_GETMOUSEKEYS, &mut now)?;
        if now.dwFlags & MKF_MOUSEKEYSON == 0 {
            return Err("Windows took the setting and did not turn Mouse Keys on".to_owned());
        }
        Ok(guard)
    }
}

/// Posts the 5 of the number pad, down and up, in each form a program can:
/// by the key's place on the keyboard, and by its two names.
fn posts_the_five() {
    let key = |name: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: name,
                // Where the 5 of the number pad is.
                wScan: 0x4C,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    };
    let forms = [
        (VIRTUAL_KEY(0), KEYEVENTF_SCANCODE),
        (VK_NUMPAD5, KEYBD_EVENT_FLAGS(0)),
        (VK_CLEAR, KEYBD_EVENT_FLAGS(0)),
    ];
    for (name, flags) in forms {
        for flags in [flags, flags | KEYEVENTF_KEYUP] {
            // SAFETY: the slice holds one whole event, of the size given.
            let posted = unsafe { SendInput(&[key(name, flags)], size_of::<INPUT>() as i32) };
            assert_eq!(posted, 1, "Windows takes the key");
            sleep(Duration::from_millis(50));
        }
        sleep(Duration::from_millis(250));
    }
}

/// Puts the pointer in the middle of `window` and says whether `top`, the
/// window it belongs to, is what shows there.
fn points_at(window: HWND, top: HWND) -> bool {
    let at = place(window);
    let (x, y) = ((at.left + at.right) / 2, (at.top + at.bottom) / 2);
    // SAFETY: the call takes two numbers.
    let moved = unsafe { SetCursorPos(x, y) }.is_ok();
    sleep(Duration::from_millis(100));
    moved && window_list::shows_at(top, x, y)
}

/// What Windows says of each press and release of the left button that
/// reaches a window of this test's own while the 5 is posted: the device,
/// the origin, and whether the question would take it for a person's.
fn clicks_as_windows_reports_them() -> Result<Vec<(i32, i32, bool)>, String> {
    class().map_err(|error| error.message())?;
    // SAFETY: the class is registered just above and the title is a
    // constant; every other argument is a value or none.
    let made = unsafe {
        let style = WS_POPUP | WS_VISIBLE;
        CreateWindowExW(
            EX_STYLE,
            CLASS,
            w!("offhand test"),
            style,
            200,
            200,
            300,
            200,
            None,
            None,
            None,
            None,
        )
    };
    let made = made.map_err(|error| error.message())?;
    let mut clicks = Vec::new();
    let pointed = points_at(made, made);
    if pointed {
        let posting = spawn(posts_the_five);
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            let Some(message) = next(FROM_INPUT) else {
                sleep(Duration::from_millis(5));
                continue;
            };
            let mut source = INPUT_MESSAGE_SOURCE::default();
            // SAFETY: the pointer is to `source`, which the call fills.
            let said = unsafe { GetCurrentInputMessageSource(&raw mut source) }.is_ok();
            if matches!(message.message, WM_LBUTTONDOWN | WM_LBUTTONUP) {
                let persons = said && real(source.deviceType, source.originId);
                clicks.push((source.deviceType.0, source.originId.0, persons));
            }
        }
        posting.join().expect("the posting thread ends");
    }
    // SAFETY: this thread made the window just above.
    unsafe { DestroyWindow(made) }.map_err(|error| error.message())?;
    pointed
        .then_some(clicks)
        .ok_or_else(|| "the test's window was not under the pointer".into())
}

#[test]
#[ignore = "for GitHub's runner only: turns on Mouse Keys, a setting of Windows, moves the \
            pointer, posts a key and shows offhand's question on the real desktop"]
fn a_click_that_mouse_keys_makes_of_a_posted_key_is_no_answer() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let _on = match MouseKeys::turn_on() {
        Ok(on) => on,
        Err(why) => {
            println!("NOT VERIFIED: Mouse Keys could not be turned on in this session: {why}");
            return;
        }
    };
    let clicks = match clicks_as_windows_reports_them() {
        Ok(clicks) => clicks,
        Err(why) => {
            println!("NOT VERIFIED: no window to read a click of Mouse Keys on: {why}");
            return;
        }
    };
    println!(
        "RAN: with Mouse Keys on, the posted 5 of the number pad made {} presses and releases \
         of the left button; Windows reported each as (device, origin, taken for a person's): \
         {clicks:?}",
        clicks.len()
    );

    let wait = Duration::from_secs(5);
    let clicking = spawn(move || {
        let (question, _) = question_there();
        // SAFETY: a handle that names no window makes the call fail.
        let ok = unsafe { GetDlgItem(Some(question), IDOK.0) }.expect("the question has OK");
        let on_ok = points_at(ok, question);
        if on_ok {
            posts_the_five();
        }
        on_ok
    });
    let started = Instant::now();
    let answer = crate::dialog::ask("A test of offhand. It closes itself.", wait);
    let waited = started.elapsed();
    let on_ok = clicking.join().expect("the clicking thread ends");
    println!(
        "RAN: the pointer was on OK of the question: {on_ok}; with the 5 posted there it \
         answered {answer:?} after {} ms",
        waited.as_millis()
    );
    assert!(on_ok, "the pointer was on OK, where the question shows");
    assert_eq!(
        answer,
        Ok(Answer::TimedOut),
        "a click of Mouse Keys is no answer"
    );
    assert!(waited >= wait, "it stayed to its deadline: {waited:?}");
    assert!(
        clicks.iter().all(|click| !click.2),
        "none is taken for a person's"
    );
}
