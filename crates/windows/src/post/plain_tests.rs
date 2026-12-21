//! The look that comes before every post: which keys count as a modifier
//! held, and that nothing is posted while one reads as held. Only the test
//! that is run by hand shares the input of a thread: one it starts itself,
//! on a desktop it makes.

use std::sync::mpsc;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HWND};
use windows::Win32::System::StationsAndDesktops::{GetThreadDesktop, SetThreadDesktop};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardState, SetKeyboardState, VK_CONTROL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowThreadProcessId, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::w;

use super::plain::{held, look, looked, plain, settled};

/// A key state with each of `down` held and each of `on` a lock turned on.
fn keys(down: &[usize], on: &[usize]) -> [u8; 256] {
    let mut keys = [0u8; 256];
    for key in down {
        keys[*key] |= 0x80;
    }
    for key in on {
        keys[*key] |= 1;
    }
    keys
}

#[test]
fn either_side_of_ctrl_alt_shift_and_win_is_a_modifier_held() {
    // Shift, Ctrl, Alt, then each side of them, then both Win keys.
    for key in [
        0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C,
    ] {
        assert!(held(&keys(&[key], &[])), "{key:#x}");
    }
    assert!(!held(&keys(&[], &[])));
    // A letter, Enter and a mouse button held are no modifier, and neither
    // is a lock that is on, nor Ctrl's own lock bit.
    assert!(!held(&keys(&[0x41, 0x0D, 0x01], &[0x14, 0x90, 0x91, 0x11])));
}

#[test]
fn the_first_look_only_gives_the_thread_the_keyboards_state() {
    // It read a modifier that was stale: the second look is the one asked.
    let mut looks = vec![false, true];
    let ran = settled(|| Ok(looks.pop().expect("two looks")), Duration::ZERO);
    assert_eq!(ran, Ok(()));
    assert!(looks.is_empty());
    // And a first look that read none is not taken for an answer.
    let mut looks = 0;
    let ran = settled(
        || {
            looks += 1;
            Ok(looks < 2)
        },
        Duration::ZERO,
    );
    assert_eq!((ran, looks), (Ok(()), 2));
}

#[test]
fn a_modifier_the_person_lets_go_is_waited_for() {
    let mut looks = 0;
    let ran = settled(
        || {
            looks += 1;
            Ok(looks < 4)
        },
        Duration::from_secs(60),
    );
    assert_eq!((ran, looks), (Ok(()), 4));
}

#[test]
fn a_modifier_that_stays_held_refuses_the_post() {
    for wait in [Duration::ZERO, Duration::from_millis(30)] {
        let refused = settled(|| Ok(true), wait).expect_err("it never reads as up");
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("modifier key"), "{refused}");
        assert!(refused.message.contains("Nothing was posted"), "{refused}");
    }
}

#[test]
fn a_look_that_fails_ends_the_wait_with_its_own_error() {
    let gone = || Error::new(ErrorCode::Refused, "could not read");
    assert_eq!(
        settled(|| Err(gone()), Duration::from_secs(60)),
        Err(gone())
    );
    let mut looks = 0;
    let second = settled(
        || {
            looks += 1;
            if looks == 2 { Err(gone()) } else { Ok(true) }
        },
        Duration::from_secs(60),
    );
    assert_eq!((second, looks), (Err(gone()), 2));
}

#[test]
fn a_look_that_windows_refuses_is_refused_and_names_what_failed() {
    let failed = |code| windows::core::Error::from_hresult(code);
    let denied = || failed(ERROR_ACCESS_DENIED.to_hresult());
    let keys = || Ok(keys(&[0x11], &[]));
    for (look, names) in [
        (looked(Err(denied()), keys(), Ok(())), "share the input"),
        (looked(Ok(()), Err(denied()), Ok(())), "read which keys"),
        // The state read holds a modifier or not: the share did not end, so
        // the app was not given the keyboard's state, and that is said.
        (looked(Ok(()), keys(), Err(denied())), "end its share"),
        (
            looked(Ok(()), Err(denied()), Err(denied())),
            "end its share",
        ),
    ] {
        let refused = look.expect_err("Windows refused a part of the look");
        assert_eq!(refused.code, ErrorCode::Refused, "{names}");
        assert!(refused.message.contains(names), "{refused}");
        assert!(refused.message.contains("Nothing was posted"), "{refused}");
    }
    assert_eq!(looked(Ok(()), keys(), Ok(())), Ok(true));
    assert_eq!(looked(Ok(()), Ok([0; 256]), Ok(())), Ok(false));
    // A window that is gone has no thread to share with: no key state of
    // any thread is touched, and the post is refused.
    let gone = plain(HWND(3 as *mut std::ffi::c_void)).expect_err("no window is there");
    assert_eq!(gone.code, ErrorCode::Refused);
    assert!(gone.message.contains("share the input"), "{gone}");
}

/// Whether the calling thread takes Ctrl as held.
fn ctrl_down() -> bool {
    // SAFETY: the call takes its argument by value.
    unsafe { GetKeyState(i32::from(VK_CONTROL.0)) < 0 }
}

/// No share plants this state: the thread sets Ctrl down in its own key
/// state and keeps it, as a thread does that missed the key going up.
#[test]
#[ignore = "makes a desktop of its own and a thread on it that takes Ctrl as held"]
fn the_first_look_gives_a_thread_with_a_modifier_stuck_down_the_keyboards_state() {
    let _desktop = crate::own_desktop::OwnDesktop::make().expect("a desktop is made");
    // SAFETY: the call takes no argument.
    let me = unsafe { GetCurrentThreadId() };
    let (says, said) = mpsc::channel::<isize>();
    let (go, waits) = mpsc::channel::<()>();
    let stuck = std::thread::spawn(move || {
        // SAFETY: the thread joins the desktop the test's thread is on
        // before it has a window; the class is the system's, the window has
        // no parent, no menu and no size, and `keys` is the 256 bytes the
        // two calls read and write. The state set is this thread's own.
        unsafe {
            let desktop = GetThreadDesktop(me).expect("the test's thread is on a desktop");
            SetThreadDesktop(desktop).expect("the thread joins it");
            let (style, more) = (WINDOW_STYLE(0), WINDOW_EX_STYLE(0));
            let class = w!("STATIC");
            let window =
                CreateWindowExW(more, class, None, style, 0, 0, 0, 0, None, None, None, None)
                    .expect("a window is made");
            for _ in 0..2 {
                let mut keys = [0u8; 256];
                GetKeyboardState(&mut keys).expect("the key state is read");
                keys[usize::from(VK_CONTROL.0)] |= 0x80;
                SetKeyboardState(&keys).expect("the key state is set");
                assert!(ctrl_down(), "the thread takes Ctrl as held");
                says.send(window.0 as isize).expect("the test listens");
                waits.recv().expect("the test goes on");
                // As an app asks, which is not the state Windows holds
                // for the thread until the thread reads it afresh.
                says.send(isize::from(ctrl_down()))
                    .expect("the test listens");
            }
            DestroyWindow(window).expect("the window is closed");
        }
    });
    let wait = Duration::from_secs(10);
    let window = HWND(said.recv_timeout(wait).expect("a window") as *mut std::ffi::c_void);
    // SAFETY: the call takes the handle by value.
    let thread = unsafe { GetWindowThreadProcessId(window, None) };
    // The first look reads what the thread took as held, and its letting
    // go gives the thread the keyboard's state, which the second reads.
    assert_eq!(look(me, thread), Ok(true), "the stuck state is read");
    assert_eq!(look(me, thread), Ok(false), "and is gone after one look");
    go.send(()).expect("the thread waits");
    assert_eq!(
        said.recv_timeout(wait),
        Ok(0),
        "the thread reads Ctrl as up"
    );
    // And the whole of what comes before a post, on a state stuck again.
    said.recv_timeout(wait).expect("Ctrl is set down again");
    assert_eq!(plain(window), Ok(()));
    go.send(()).expect("the thread waits");
    assert_eq!(
        said.recv_timeout(wait),
        Ok(0),
        "the thread reads Ctrl as up"
    );
    stuck.join().expect("the thread ends");
    println!(
        "RAN: Ctrl stuck down in a thread's own key state was read by the first look, gone at the \
         second, and the thread then read it as up"
    );
}
