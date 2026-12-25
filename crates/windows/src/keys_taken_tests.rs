//! When an app has taken a key, and what a typed key waits for.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use offhand_core::actions::{Button, Key, NamedKey};
use offhand_core::error::ErrorCode;
use offhand_core::platform::{InputEvent, InputKey, Modifier};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, MSG, PostMessageW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CHAR,
};
use windows::core::w;

use crate::keys_taken::{Answer, answered, asked, paced, posted};

const LONG: Duration = Duration::from_secs(60);

#[test]
fn an_app_has_taken_what_was_posted_once_it_answered_often_enough() {
    let count = |yes: usize, last: Answer| {
        let mut calls = 0;
        let answer = answered(
            6,
            |_| {
                calls += 1;
                if calls <= yes { Answer::Came } else { last }
            },
            LONG,
        );
        (answer, calls)
    };
    assert_eq!(count(usize::MAX, Answer::Late), (Answer::Came, 6));
    assert_eq!(count(3, Answer::Late), (Answer::Late, 4));
    assert_eq!(count(0, Answer::Unknown), (Answer::Unknown, 1));
    let no_time = answered(6, |_| Answer::Came, Duration::ZERO);
    assert_eq!(no_time, Answer::Late);
}

fn key(key: NamedKey, down: bool) -> InputEvent {
    let key = InputKey::Key(Key::Named(key));
    if down {
        InputEvent::KeyDown(key)
    } else {
        InputEvent::KeyUp(key)
    }
}

#[test]
fn a_character_and_a_key_that_went_up_are_waited_for_and_nothing_else_is() {
    let ctrl = InputKey::Modifier(Modifier::Ctrl);
    for (event, waits) in [
        (InputEvent::Text("a".to_owned()), true),
        (key(NamedKey::Enter, true), false),
        (key(NamedKey::Enter, false), true),
        (InputEvent::KeyDown(ctrl), false),
        (InputEvent::KeyUp(ctrl), false),
        (InputEvent::ButtonDown(Button::Left), false),
    ] {
        let (asks, sent) = (Cell::new(0), Cell::new(false));
        let app = |_, _| {
            assert!(sent.get(), "the app is asked after the event");
            asks.set(asks.get() + 1);
            Answer::Came
        };
        let send = || {
            sent.set(true);
            Ok(())
        };
        let done = paced(&event, &AtomicBool::new(false), app, send);
        assert_eq!(done, Ok(()), "{event:?}");
        assert_eq!(asks.get(), i32::from(waits), "{event:?}");
    }
}

/// The key a slow app is still busy with may open a dialog, which would take
/// the next. What offhand holds down is let go of all the same.
#[test]
fn no_key_goes_down_while_the_app_is_busy_with_the_last_one() {
    let (busy, answer) = (AtomicBool::new(false), Cell::new(Answer::Late));
    let app = |_, _| answer.get();
    let sent = Cell::new(0);
    let send = |event: &InputEvent| {
        paced(event, &busy, app, || {
            sent.set(sent.get() + 1);
            Ok(())
        })
    };
    let a = InputEvent::Text("a".to_owned());
    assert_eq!(send(&a), Ok(()), "that one went out");
    for next in [&a, &key(NamedKey::Tab, true)] {
        let held = send(next).expect_err("the app is busy");
        assert_eq!(held.code, ErrorCode::Io);
        assert!(held.message.contains("was not typed"), "{held}");
    }
    assert_eq!(sent.get(), 1);
    for lets_go in [
        key(NamedKey::Tab, false),
        InputEvent::ButtonUp(Button::Left),
    ] {
        assert_eq!(send(&lets_go), Ok(()), "{lets_go:?}");
    }
    // An app that answers again takes the next, and so does one that offhand
    // cannot ask, as one run as administrator.
    for now in [Answer::Came, Answer::Unknown] {
        busy.store(true, Ordering::Relaxed);
        answer.set(now);
        assert_eq!(send(&a), Ok(()), "{now:?}");
    }
}

/// An app that spends `busy` on each character it takes, and says each. The
/// message `WM_APP` ends it.
fn app(busy: Duration) -> (HWND, Receiver<usize>, JoinHandle<()>) {
    let (made, window) = mpsc::channel::<isize>();
    let (says, said) = mpsc::channel();
    let runs = thread::spawn(move || {
        // SAFETY: the class is the system's, the window has no parent, no
        // menu and no size, and `message` outlives each call that is given it.
        unsafe {
            let (style, more) = (WINDOW_STYLE(0), WINDOW_EX_STYLE(0));
            let class = w!("STATIC");
            let window =
                CreateWindowExW(more, class, None, style, 0, 0, 0, 0, None, None, None, None)
                    .expect("a window is made");
            made.send(window.0 as isize).expect("the test listens");
            let mut message = MSG::default();
            while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
                if message.message == WM_APP {
                    break;
                }
                if message.message == WM_CHAR {
                    thread::sleep(busy);
                    _ = says.send(message.wParam.0);
                }
                DispatchMessageW(&raw const message);
            }
            DestroyWindow(window).expect("the window is closed");
        }
    });
    let window = window.recv().expect("the app has a window");
    (HWND(window as *mut c_void), said, runs)
}

/// What an accessibility action after a typed text relies on: a message that
/// is sent goes past those that wait, unless they were waited for.
#[test]
fn every_character_was_taken_once_that_is_said_and_not_before() {
    let post = |to: HWND, message: u32, character: usize| {
        // SAFETY: the call takes its arguments by value.
        unsafe { PostMessageW(Some(to), message, WPARAM(character), LPARAM(1)) }
            .expect("the message is queued");
    };
    let (window, said, runs) = app(Duration::from_millis(2));
    for character in 0..100 {
        post(window, WM_CHAR, character);
    }
    assert_eq!(asked(window, LONG), Answer::Came);
    let early = said.try_iter().count();
    assert!(early < 100, "a sent message went past the characters");
    assert_eq!(posted(window, 100, LONG), Answer::Came);
    assert_eq!(early + said.try_iter().count(), 100, "all were taken");

    // One that is busy for longer than it is given is late.
    let (slow, _said, slows) = app(Duration::from_millis(500));
    post(slow, WM_CHAR, 0);
    let began = Instant::now();
    assert_eq!(posted(slow, 1, Duration::from_millis(100)), Answer::Late);
    assert!(began.elapsed() < Duration::from_millis(400));
    for (window, app) in [(window, runs), (slow, slows)] {
        post(window, WM_APP, 0);
        app.join().expect("the app ends");
        assert_eq!(asked(window, LONG), Answer::Unknown, "it is gone");
    }
}
