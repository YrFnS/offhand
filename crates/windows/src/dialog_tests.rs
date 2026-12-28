//! The question's own rules: which click is an answer, whose input counts,
//! and which messages are looked at. The one window those tests make is
//! never shown.
//!
//! The last test shows the question, on a desktop it makes, where nobody
//! sees it, and does to it what any program could. It posts no key and
//! moves no pointer. It is ignored by default; run it by hand with
//! `cargo test -p offhand-windows --lib dialog_tests -- --ignored --nocapture`.
//! The question on the person's desktop is in `own_desktop_tests` and in
//! `tests/dialog.rs`.

use std::ffi::c_void;
use std::sync::PoisonError;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::platform::Answer;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::StationsAndDesktops::{HDESK, SetThreadDesktop};
use windows::Win32::UI::Input::{
    IMDT_KEYBOARD, IMDT_MOUSE, IMDT_PEN, IMDT_TOUCH, IMDT_TOUCHPAD, IMDT_UNAVAILABLE, IMO_HARDWARE,
    IMO_INJECTED, IMO_SYSTEM, IMO_UNAVAILABLE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, CreateWindowExW, DestroyWindow, FindWindowW, GUITHREADINFO, GWL_EXSTYLE, GetDlgItem,
    GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
    IDOK, IsWindowVisible, PM_QS_POSTMESSAGE, PostMessageW, SendMessageW, WINDOW_EX_STYLE, WM_CHAR,
    WM_CLOSE, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::w;

use crate::dialog::{Button, CLASS, Click, GRACE, INPUT, class, judge, next, person, real};
use crate::own_desktop::OwnDesktop;
use crate::own_desktop_tests::{ALONE, desktop_of, this_thread};

const LATE: Duration = Duration::from_secs(2);

fn press(on: Option<Button>) -> Click {
    Click {
        release: false,
        person: true,
        on,
        after: LATE,
    }
}

fn release(on: Option<Button>) -> Click {
    Click {
        release: true,
        ..press(on)
    }
}

/// What a press and then a release are to a question nothing is pressed in.
fn clicked(down: Click, up: Click) -> Option<Answer> {
    let mut pressed = None;
    assert_eq!(
        judge(&mut pressed, down),
        None,
        "a press alone is no answer"
    );
    judge(&mut pressed, up)
}

#[test]
fn a_press_and_its_release_inside_one_button_answer_and_nothing_else_does() {
    let (yes, no) = (Some(Button::Yes), Some(Button::No));
    assert_eq!(clicked(press(yes), release(yes)), Some(Answer::Yes));
    assert_eq!(clicked(press(no), release(no)), Some(Answer::No));
    // Dragged from one button to the other, off a button, or onto one.
    for (down, up) in [(yes, no), (no, yes), (yes, None), (None, yes), (None, None)] {
        assert_eq!(clicked(press(down), release(up)), None, "{down:?} {up:?}");
    }
    // A release with no press before it, and one after a click that ended.
    let mut pressed = None;
    assert_eq!(judge(&mut pressed, release(yes)), None);
    assert_eq!(judge(&mut pressed, press(yes)), None);
    assert_eq!(judge(&mut pressed, release(None)), None);
    assert_eq!(
        judge(&mut pressed, release(yes)),
        None,
        "that press is over"
    );
    // A second press takes the place of the first.
    assert_eq!(judge(&mut pressed, press(yes)), None);
    assert_eq!(judge(&mut pressed, press(None)), None);
    assert_eq!(judge(&mut pressed, release(yes)), None);
}

#[test]
fn a_press_right_after_the_window_opened_is_ignored_and_its_release_with_it() {
    let yes = Some(Button::Yes);
    let early = |click: Click, after| Click { after, ..click };
    let just_before = GRACE - Duration::from_millis(1);
    for after in [Duration::ZERO, just_before] {
        let down = early(press(yes), after);
        assert_eq!(clicked(down, release(yes)), None, "{after:?}");
    }
    assert_eq!(
        clicked(early(press(yes), GRACE), early(release(yes), GRACE)),
        Some(Answer::Yes)
    );
}

#[test]
fn what_no_person_did_is_ignored_and_is_no_answer_either() {
    let (yes, no) = (Some(Button::Yes), Some(Button::No));
    let posted = |click: Click| Click {
        person: false,
        ..click
    };
    for on in [yes, no] {
        assert_eq!(clicked(posted(press(on)), posted(release(on))), None);
        assert_eq!(clicked(posted(press(on)), release(on)), None);
        assert_eq!(clicked(press(on), posted(release(on))), None);
    }
    // The person's own click still counts beside what a program posts, and
    // a press of a program's ends the person's.
    let mut pressed = None;
    assert_eq!(judge(&mut pressed, press(yes)), None);
    assert_eq!(judge(&mut pressed, posted(release(yes))), None);
    assert_eq!(judge(&mut pressed, release(yes)), Some(Answer::Yes));
    assert_eq!(judge(&mut pressed, press(yes)), None);
    assert_eq!(judge(&mut pressed, posted(press(yes))), None);
    assert_eq!(judge(&mut pressed, release(yes)), None);
}

#[test]
fn only_a_mouse_or_a_touchpad_of_the_machine_is_the_persons() {
    assert!(real(IMDT_MOUSE, IMO_HARDWARE));
    assert!(real(IMDT_TOUCHPAD, IMO_HARDWARE));
    for origin in [IMO_INJECTED, IMO_SYSTEM, IMO_UNAVAILABLE] {
        assert!(!real(IMDT_MOUSE, origin), "{origin:?}");
        assert!(!real(IMDT_TOUCHPAD, origin), "{origin:?}");
    }
    for device in [IMDT_KEYBOARD, IMDT_TOUCH, IMDT_PEN, IMDT_UNAVAILABLE] {
        assert!(!real(device, IMO_HARDWARE), "{device:?}");
    }
}

/// The question looks only at what `next(INPUT)` gives it. A click another
/// program posts to its window is not among that, and Windows names no
/// device for it.
#[test]
fn a_click_that_a_program_posts_is_not_among_the_input_and_has_no_device() {
    class().expect("Windows registers the question's class");
    // SAFETY: the class is registered just above and the title is a
    // constant; every other argument is a value or none.
    let made = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("offhand"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    };
    let made = made.expect("a window that is never shown");
    for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
        // SAFETY: the window is this thread's own, and the message carries
        // numbers and no pointer.
        unsafe { PostMessageW(Some(made), message, WPARAM(1), LPARAM(0)) }.expect("it is posted");
    }
    assert!(next(INPUT).is_none(), "no input waits");
    for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
        let posted = next(PM_QS_POSTMESSAGE).expect("what was posted waits elsewhere");
        assert_eq!((posted.hwnd, posted.message), (made, message));
        assert!(!person(), "Windows names no device for it");
    }
    assert!(next(PM_QS_POSTMESSAGE).is_none());
    // SAFETY: this thread made the window just above.
    unsafe { DestroyWindow(made) }.expect("it is there");
}

/// What a second thread saw of the question while the first asked.
#[derive(Debug)]
struct Looked {
    visible: bool,
    /// Marked as above the other windows, and as never activated.
    above: bool,
    /// Its thread has an active window, or one with the keyboard.
    active: bool,
    in_front: bool,
}

/// Waits for the question on the desktop of the calling thread, lets the
/// time pass in which a press is ignored anyway, and looks at it.
fn question_there() -> (HWND, Looked) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let found = loop {
        // SAFETY: both strings are constants that end in a zero.
        match unsafe { FindWindowW(CLASS, w!("offhand")) } {
            Ok(found) => break found,
            Err(_) if Instant::now() > deadline => panic!("no question opened there"),
            Err(_) => sleep(Duration::from_millis(20)),
        }
    };
    sleep(GRACE + Duration::from_millis(200));
    let mut gui = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..GUITHREADINFO::default()
    };
    // SAFETY: each call takes the handle by value and only looks, and the
    // pointer is to `gui`, whose first field holds its size.
    let looked = unsafe {
        let thread = GetWindowThreadProcessId(found, None);
        GetGUIThreadInfo(thread, &raw mut gui).expect("Windows says what the thread has");
        let style = GetWindowLongW(found, GWL_EXSTYLE) as u32;
        let asked = WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0;
        Looked {
            visible: IsWindowVisible(found).as_bool(),
            above: style & asked == asked,
            active: !gui.hwndActive.is_invalid() || !gui.hwndFocus.is_invalid(),
            in_front: GetForegroundWindow() == found,
        }
    };
    (found, looked)
}

/// Does to the question what any program can: a click in the middle of OK,
/// posted and then sent; the message that presses a real button, sent to
/// OK; and the keys that press one.
fn answer_as_a_program(question: HWND) {
    // SAFETY: every message carries numbers and no pointer, the handles are
    // taken by value, and each pointer is to a local the call fills.
    unsafe {
        let ok = GetDlgItem(Some(question), IDOK.0).expect("the question has OK");
        let mut place = RECT::default();
        GetWindowRect(ok, &raw mut place).expect("OK has a place");
        let mut middle = POINT {
            x: (place.left + place.right) / 2,
            y: (place.top + place.bottom) / 2,
        };
        assert!(ScreenToClient(question, &raw mut middle).as_bool());
        let at = LPARAM((middle.y << 16 | middle.x & 0xFFFF) as isize);
        for (message, held) in [(WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
            PostMessageW(Some(question), message, WPARAM(held), at).expect("it is posted");
        }
        for (message, held) in [(WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
            SendMessageW(question, message, Some(WPARAM(held)), Some(at));
        }
        SendMessageW(ok, BM_CLICK, None, None);
        // Enter, Space and the letter Y.
        for key in [0x0D_usize, 0x20, 0x59] {
            for message in [WM_KEYDOWN, WM_CHAR, WM_KEYUP] {
                PostMessageW(Some(question), message, WPARAM(key), LPARAM(0)).expect("posted");
            }
        }
    }
}

/// The question itself, asked by a thread that is on a desktop of the
/// agent's own, so that it opens there and nothing shows on the person's.
/// No mouse reaches that desktop, so nothing here is a person's click.
#[test]
#[ignore = "makes a desktop of its own and shows offhand's question there twice, with its sound"]
fn on_a_desktop_of_its_own_the_question_takes_no_message_for_an_answer_and_a_close_for_a_no() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let persons = desktop_of(this_thread());
    let own = OwnDesktop::make().expect("Windows makes a desktop and puts this thread on it");
    assert_ne!(desktop_of(this_thread()), persons, "this thread asks there");
    let desktop = own.handle().0 as usize;
    let wait = Duration::from_millis(2500);
    for closes in [false, true] {
        let second = std::thread::spawn(move || {
            // SAFETY: the handle is open until `own` is dropped, after this
            // thread has ended, and the thread has no window yet.
            unsafe { SetThreadDesktop(HDESK(desktop as *mut c_void)) }
                .expect("the second thread joins the desktop");
            let (question, looked) = question_there();
            if closes {
                // SAFETY: the message carries numbers and no pointer.
                unsafe { PostMessageW(Some(question), WM_CLOSE, WPARAM(0), LPARAM(0)) }
                    .expect("it is posted");
            } else {
                answer_as_a_program(question);
            }
            looked
        });
        let started = Instant::now();
        let answer = crate::dialog::ask("A test of offhand. It closes itself.", wait);
        let waited = started.elapsed();
        let looked = second.join().expect("the second thread ends");
        assert!(looked.visible && looked.above, "{looked:?}");
        assert!(!looked.active && !looked.in_front, "{looked:?}");
        if closes {
            assert_eq!(answer, Ok(Answer::No), "a request to close it is a no");
            assert!(waited < wait, "{waited:?}");
        } else {
            assert_eq!(answer, Ok(Answer::TimedOut), "nothing sent is an answer");
            assert!(waited >= wait, "it stayed to its deadline: {waited:?}");
            assert!(waited < wait + Duration::from_secs(1), "{waited:?}");
        }
        // SAFETY: both strings are constants that end in a zero.
        let left = unsafe { FindWindowW(CLASS, w!("offhand")) };
        assert!(left.is_err(), "nothing is left there");
        println!(
            "RAN: on {:?} the question was {looked:?}; a program {}; it answered {answer:?} \
             after {} ms",
            desktop_of(this_thread()),
            if closes {
                "asked it to close"
            } else {
                "clicked OK by messages and pressed Enter, Space and Y"
            },
            waited.as_millis()
        );
    }
    drop(own);
    assert_eq!(desktop_of(this_thread()), persons, "the thread is back");
}
