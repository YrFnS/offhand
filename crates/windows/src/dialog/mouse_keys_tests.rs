//! Mouse Keys, the setting of Windows that lets the number pad stand in
//! for the mouse: with it on, the 5 of the number pad makes Windows itself
//! click. A key that a program posts is injected input; whether the click
//! Windows makes of it reaches the question as the mouse of the machine is
//! what this asks. If it did, a program could say yes by a key.
//!
//! "No click was read" says nothing while Mouse Keys is idle, so each try
//! first posts the 6, which moves the pointer, and says whether it moved.
//! The number pad is the mouse in one state of Num Lock only, and a key
//! can be posted in three forms, so there are six tries: three as Num Lock
//! stands, and three after a posted Num Lock key.
//!
//! The one test is for GitHub's runner only. It turns Mouse Keys on for the
//! session, and puts the setting, Num Lock and the pointer back when it
//! ends, however it ends; it moves the pointer, posts keys, which a window in front may
//! take as typed, and shows offhand's question on the real desktop. Never
//! run it on a computer someone is using. Run it by hand with
//! `cargo test -p offhand-windows --lib mouse_keys -- --ignored --nocapture`.

use std::ffi::c_void;
use std::sync::PoisonError;
use std::thread::{sleep, spawn};
use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::platform::Answer;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Accessibility::MOUSEKEYS;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, SendInput, VIRTUAL_KEY, VK_CLEAR,
    VK_NUMLOCK, VK_NUMPAD5, VK_NUMPAD6, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MKF_AVAILABLE, MKF_MOUSEKEYSON, MKF_REPLACENUMBERS, SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS,
    SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetCursorPos,
    SystemParametersInfoW,
};

use super::clicked_tests::{clicks, pointer, question_with_ok};
use super::{Click, GRACE, Verdict};
use crate::dialog::real;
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

fn moves_to(at: POINT) {
    // SAFETY: the call takes two numbers.
    _ = unsafe { SetCursorPos(at.x, at.y) };
    sleep(Duration::from_millis(100));
}

/// Posts one key, down for `held` and up, and says whether Windows took
/// both.
fn posts_key(name: VIRTUAL_KEY, place: u16, flags: KEYBD_EVENT_FLAGS, held: Duration) -> bool {
    let mut taken = true;
    for flags in [flags, flags | KEYEVENTF_KEYUP] {
        let event = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: name,
                    wScan: place,
                    dwFlags: flags,
                    ..KEYBDINPUT::default()
                },
            },
        };
        // SAFETY: the slice holds one whole event, of the size given.
        taken &= unsafe { SendInput(&[event], size_of::<INPUT>() as i32) } == 1;
        sleep(held);
    }
    taken
}

/// Posts the Num Lock key, as Microsoft's own example of it does.
fn posts_num_lock() -> bool {
    let held = Duration::from_millis(100);
    posts_key(VK_NUMLOCK, 0x45, KEYEVENTF_EXTENDEDKEY, held)
}

/// The setting of Mouse Keys and the place of the pointer as the test
/// found them, and whether the test has changed Num Lock. Dropping it puts
/// all three back, on every way out of the test, a failed check included.
struct Before {
    keys: MOUSEKEYS,
    pointer: POINT,
    num_lock_changed: bool,
}

impl Drop for Before {
    fn drop(&mut self) {
        // Nothing here fails the test: it may run while a check fails.
        if let Err(why) = setting(SPI_SETMOUSEKEYS, &mut self.keys) {
            println!("NOT PUT BACK: the setting of Mouse Keys as it was: {why}");
        }
        if self.num_lock_changed && !posts_num_lock() {
            println!("NOT PUT BACK: Num Lock as it was: Windows did not take the key");
        }
        moves_to(self.pointer);
    }
}

impl Before {
    fn read() -> Result<Self, String> {
        let mut keys = MOUSEKEYS::default();
        setting(SPI_GETMOUSEKEYS, &mut keys)?;
        Ok(Self {
            keys,
            pointer: pointer(),
            num_lock_changed: false,
        })
    }

    /// Turns Mouse Keys on and gives the flags Windows reads back. Which
    /// state of Num Lock makes the number pad the mouse is left as it was.
    fn turn_on(&self) -> Result<u32, String> {
        let mut on = self.keys;
        on.dwFlags |= MKF_MOUSEKEYSON | MKF_AVAILABLE;
        setting(SPI_SETMOUSEKEYS, &mut on)?;
        sleep(Duration::from_millis(200));
        let mut now = MOUSEKEYS::default();
        setting(SPI_GETMOUSEKEYS, &mut now)?;
        Ok(now.dwFlags)
    }

    fn change_num_lock(&mut self) {
        // Noted first: a key that fails half way is still put back.
        self.num_lock_changed = !self.num_lock_changed;
        assert!(posts_num_lock(), "Windows takes the Num Lock key");
    }
}

/// A key of the number pad: where it is on the keyboard, its name as a
/// number, and the name it has while Num Lock is off.
struct Key {
    place: u16,
    number: VIRTUAL_KEY,
    plain: VIRTUAL_KEY,
}

/// Clicks the button Mouse Keys has chosen, the left one unless changed.
const FIVE: Key = Key {
    place: 0x4C,
    number: VK_NUMPAD5,
    plain: VK_CLEAR,
};

/// Moves the pointer to the right.
const SIX: Key = Key {
    place: 0x4D,
    number: VK_NUMPAD6,
    plain: VK_RIGHT,
};

/// The forms a program can post a key in.
const FORMS: [&str; 3] = [
    "its place on the keyboard alone",
    "its name as a number",
    "the name it has without Num Lock",
];

/// Posts `key` in the form `form` of `FORMS`, down for `held` and up.
fn posts(key: &Key, form: usize, held: Duration) {
    let (name, flags) = match form {
        0 => (VIRTUAL_KEY(0), KEYEVENTF_SCANCODE),
        1 => (key.number, KEYBD_EVENT_FLAGS(0)),
        _ => (key.plain, KEYBD_EVENT_FLAGS(0)),
    };
    let taken = posts_key(name, key.place, flags, held);
    assert!(taken, "Windows takes the key");
}

/// Whether the pointer moves when the 6 is posted in the form `form`:
/// whether Mouse Keys acts on a posted key at all.
fn the_six_moves_the_pointer(form: usize) -> bool {
    // A place on the main display with room to the right.
    moves_to(POINT { x: 300, y: 300 });
    let from = pointer();
    posts(&SIX, form, Duration::from_millis(300));
    pointer() != from
}

/// Shows the question, puts the pointer on its OK after the time in which
/// a press is ignored anyway, and posts the 5 there in the form `form`.
/// Gives whether the pointer was on OK where the question shows, the
/// answer, and each press and release the question read.
fn the_five_on_ok(form: usize) -> (bool, Result<Answer, Error>, Vec<(Click, Verdict)>) {
    clicks();
    let clicking = spawn(move || {
        let (question, ok) = question_with_ok();
        sleep(GRACE + Duration::from_millis(300));
        moves_to(ok);
        let at = pointer();
        let on_ok = (at.x, at.y) == (ok.x, ok.y) && window_list::shows_at(question, at.x, at.y);
        if on_ok {
            posts(&FIVE, form, Duration::from_millis(100));
        }
        on_ok
    });
    let wait = Duration::from_millis(2500);
    let answer = crate::dialog::ask("A test of offhand. It closes itself.", wait);
    let on_ok = clicking.join().expect("the clicking thread ends");
    (on_ok, answer, clicks())
}

#[test]
#[ignore = "for GitHub's runner only: turns on Mouse Keys, a setting of Windows, moves the \
            pointer, posts keys and shows offhand's question on the real desktop"]
fn a_click_that_mouse_keys_makes_of_a_posted_key_is_no_answer() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut before = match Before::read() {
        Ok(before) => before,
        Err(why) => {
            println!("NOT VERIFIED: Windows did not say how Mouse Keys is set: {why}");
            return;
        }
    };
    // SAFETY: the call takes a key code by value.
    let num_lock = unsafe { GetKeyState(i32::from(VK_NUMLOCK.0)) } & 1 != 0;
    let mut acted = false;
    for changed in [false, true] {
        if changed {
            before.change_num_lock();
        }
        let flags = match before.turn_on() {
            Ok(flags) => flags,
            Err(why) => {
                println!("NOT VERIFIED: Mouse Keys could not be turned on here: {why}");
                return;
            }
        };
        let (on, available) = (flags & MKF_MOUSEKEYSON != 0, flags & MKF_AVAILABLE != 0);
        let with_num_lock = flags & MKF_REPLACENUMBERS != 0;
        println!(
            "RAN: Mouse Keys set, and Windows reads back the flags {flags:#x}: on {on}, \
             available {available}, the number pad is the mouse while Num Lock is on \
             {with_num_lock}; Num Lock was on at the start: {num_lock}; a Num Lock key was \
             posted since: {changed}"
        );
        if !on || !available {
            println!("NOT VERIFIED: Windows took the setting and did not turn Mouse Keys on");
            return;
        }
        for (form, named) in FORMS.iter().enumerate() {
            let moved = the_six_moves_the_pointer(form);
            acted |= moved;
            let (on_ok, answer, read) = the_five_on_ok(form);
            let seen: Vec<_> = read
                .iter()
                .map(|(click, verdict)| {
                    let from = click.from;
                    let what = if click.release { "release" } else { "press" };
                    (what, from.deviceType.0, from.originId.0, *verdict)
                })
                .collect();
            println!(
                "RAN: Num Lock key posted: {changed}; keys posted by {named}: the 6 moved the \
                 pointer: {moved}; the pointer was on OK: {on_ok}; the 5 there made {} presses \
                 and releases that the question read, as (which, device, origin, verdict): \
                 {seen:?}; it answered {answer:?}",
                seen.len()
            );
            assert!(on_ok, "the pointer was on OK, where the question shows");
            assert_eq!(answer, Ok(Answer::TimedOut), "no answer by a key");
            for (click, verdict) in read {
                let from = click.from;
                assert!(!real(from.deviceType, from.originId), "{click:?}");
                let counted = matches!(verdict, Verdict::Held(_) | Verdict::Answers(_));
                assert!(!counted, "not taken for a person's: {click:?} {verdict:?}");
            }
        }
    }
    if acted {
        println!("RAN: Mouse Keys acted on posted keys, and no click of it answered the question");
    } else {
        println!("NOT VERIFIED: Mouse Keys did not act on posted keys in this session");
    }
}
