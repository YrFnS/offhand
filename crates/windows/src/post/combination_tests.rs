//! Keys and clicks with a modifier held: which messages they are, what the
//! app reads while it takes them, and that nothing stays held.

use std::ffi::c_void;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use offhand_core::actions::{Button, Key, Modifiers, NamedKey};
use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, MSG, PostMessageW,
    PostQuitMessage, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CHAR, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::core::w;

use super::click::clicked;
use super::combination::{down, send_held, taken, with};
use super::{Message, pressed};

fn held(modifiers: &str) -> Modifiers {
    Modifiers::parse(modifiers).expect("they are modifiers")
}

#[test]
fn a_message_says_which_modifiers_are_down_as_windows_makes_it() {
    let key = |key| pressed(Key::Named(key)).expect("the key has a code");
    let kinds = |modifiers, messages: [Message; 2]| {
        let of = messages.map(|message| with(held(modifiers), message));
        of.map(|(kind, w, l)| (kind, w, l >> 29 & 1))
    };
    let (left, four) = (key(NamedKey::Left), key(NamedKey::F(4)));
    assert_eq!(
        kinds("ctrl+shift", left),
        [(WM_KEYDOWN, 0x25, 0), (WM_KEYUP, 0x25, 0)]
    );
    // Alt alone makes a key the system's, and Ctrl beside it does not.
    assert_eq!(
        kinds("alt", four),
        [(WM_SYSKEYDOWN, 0x73, 1), (WM_SYSKEYUP, 0x73, 1)]
    );
    assert_eq!(
        kinds("ctrl+alt", four),
        [(WM_KEYDOWN, 0x73, 1), (WM_KEYUP, 0x73, 1)]
    );
    let click = clicked(7, Button::Left);
    let buttons = |modifiers| click.map(|message| with(held(modifiers), message));
    assert_eq!(
        buttons("ctrl+shift"),
        [(WM_LBUTTONDOWN, 1 | 4 | 8, 7), (WM_LBUTTONUP, 4 | 8, 7)]
    );
    // A mouse message has no bit for Alt.
    assert_eq!(buttons("alt"), click);
}

#[test]
fn the_modifiers_go_down_and_every_other_key_and_lock_stays() {
    let mut keys = [0; 256];
    (keys[0x14], keys[0x41], keys[0x11]) = (1, 0x81, 1);
    let mut expected = keys;
    for (code, state) in [(0x11, 0x81), (0xA2, 0x80), (0x12, 0x80), (0xA4, 0x80)] {
        expected[code] = state;
    }
    assert_eq!(down(keys, held("ctrl+alt")), expected);
    assert_eq!(down(keys, Modifiers::default()), keys);
}

#[test]
fn an_app_has_taken_what_was_posted_once_it_answered_often_enough() {
    let long = Duration::from_secs(60);
    let mut asked = 0;
    let mut count = |yes: usize| {
        asked = 0;
        let all = taken(
            2,
            |_| {
                asked += 1;
                asked <= yes
            },
            long,
        );
        (all, asked)
    };
    assert_eq!(count(usize::MAX), (true, 6), "one each, and four more");
    assert_eq!(count(3), (false, 4), "it stopped answering");
    assert!(!taken(2, |_| true, Duration::ZERO), "no time is left");
}

/// Which of Ctrl, Shift and Alt the calling thread reads as down.
fn read() -> [bool; 3] {
    // SAFETY: the call takes its argument by value.
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) < 0 };
    [VK_CONTROL, VK_SHIFT, VK_MENU].map(down)
}

/// What the app says of each message it takes: the message, its `wParam`, and
/// the modifiers it reads.
type Took = (u32, usize, [bool; 3]);

/// An app: a window on a thread of its own that takes messages as apps do. It
/// is busy with a mouse press for `busy`, and `WM_APP` ends it.
fn app(says: Sender<Took>, busy: Duration) -> (HWND, thread::JoinHandle<()>) {
    let (made, window) = mpsc::channel::<isize>();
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
                    DestroyWindow(window).expect("the window is closed");
                    PostQuitMessage(0);
                    continue;
                }
                _ = says.send((message.message, message.wParam.0, read()));
                if message.message == WM_LBUTTONDOWN {
                    thread::sleep(busy);
                }
                _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
    });
    let window = window.recv().expect("the app has a window");
    (HWND(window as *mut c_void), runs)
}

fn post(to: HWND, (message, w, l): Message) -> windows::core::Result<()> {
    // SAFETY: the call takes its arguments by value.
    unsafe { PostMessageW(Some(to), message, WPARAM(w), LPARAM(l)) }
}

/// The two threads share the state of their keys, as an app and offhand do on
/// the agent's own desktop. Here both are of the desktop the tests run on, and
/// no key of anybody's is touched: the messages go to the one window.
#[test]
fn an_app_reads_the_modifiers_while_it_takes_the_press_and_not_after() {
    let (says, said) = mpsc::channel();
    let (window, runs) = app(says, Duration::ZERO);
    let took = |kind: u32| {
        let wait = Duration::from_secs(5);
        let of = |wanted: &Took| wanted.0 == kind;
        std::iter::from_fn(|| said.recv_timeout(wait).ok()).find(of)
    };
    let s = pressed(Key::Char('s')).expect("the key has a code");
    for (modifiers, reads) in [
        ("ctrl", [true, false, false]),
        ("ctrl+shift", [true, true, false]),
    ] {
        let sent = send_held(window, held(modifiers), &s, |message| post(window, message));
        assert_eq!(sent, Ok(()), "{modifiers}");
        assert_eq!(took(WM_KEYDOWN), Some((WM_KEYDOWN, 0x53, reads)));
        assert_eq!(took(WM_KEYUP), Some((WM_KEYUP, 0x53, reads)));
        if modifiers == "ctrl" {
            // What the app made of the key: the character of Ctrl and S.
            assert_eq!(took(WM_CHAR), Some((WM_CHAR, 0x13, reads)));
        }
        post(window, s[0]).expect("a plain key is posted");
        let plain = took(WM_KEYDOWN);
        assert_eq!(plain, Some((WM_KEYDOWN, 0x53, [false; 3])), "{modifiers}");
        assert_eq!(read(), [false; 3], "this thread holds none either");
    }

    // A post that Windows refuses lets go too.
    let gone = || windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL);
    let refused = send_held(window, held("ctrl"), &s, |_| Err(gone()));
    assert_eq!(refused.map_err(|error| error.code), Err(ErrorCode::Io));
    // And so does a panic.
    let broken =
        std::panic::catch_unwind(|| send_held(window, held("alt"), &s, |_| panic!("on purpose")));
    assert!(broken.is_err());
    post(window, s[0]).expect("a plain key is posted");
    assert_eq!(took(WM_KEYDOWN), Some((WM_KEYDOWN, 0x53, [false; 3])));
    post(window, (WM_APP, 0, 0)).expect("the app is ended");
    runs.join().expect("the app ends");
}

/// The modifier is down for as long as the app is busy with the press, and an
/// app that does not answer to begin with gets nothing.
#[test]
fn a_busy_app_keeps_the_modifier_and_one_that_does_not_answer_gets_nothing() {
    let (says, said) = mpsc::channel();
    let (window, runs) = app(says, Duration::from_millis(400));
    let click = clicked(0, Button::Left);
    let sent = send_held(window, held("ctrl"), &click, |message| {
        post(window, message)
    });
    assert_eq!(sent, Ok(()));
    let took: Vec<Took> = said.try_iter().collect();
    let ctrl = [true, false, false];
    let down = (WM_LBUTTONDOWN, 1 | 8, ctrl);
    let up = (WM_LBUTTONUP, 8, ctrl);
    let both = took.contains(&down) && took.contains(&up);
    assert!(both, "both were taken by then, with Ctrl down: {took:?}");
    post(window, (WM_APP, 0, 0)).expect("the app is ended");
    runs.join().expect("the app ends");

    // The window is gone, which answers nobody.
    let mut posted = 0;
    let refused = send_held(window, held("ctrl"), &click, |_| {
        posted += 1;
        Ok(())
    });
    let refused = refused.expect_err("it does not answer");
    assert_eq!((refused.code, posted), (ErrorCode::Refused, 0));
    assert!(refused.message.contains("nothing was posted"), "{refused}");
}
