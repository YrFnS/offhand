//! The question itself, shown on a desktop the test makes, where nobody
//! sees it, while a second thread does to it what any program could. It
//! posts no key and moves no pointer. It is ignored by default; run it by
//! hand with
//! `cargo test -p offhand-windows --lib shown_tests -- --ignored --nocapture`.
//! What would move the question or hold it is in `held_tests`, and the
//! question on the person's desktop in `own_desktop_tests` and in
//! `tests/dialog.rs`.

use std::ffi::c_void;
use std::sync::PoisonError;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::Answer;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::StationsAndDesktops::{HDESK, SetThreadDesktop};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, FindWindowExW, FindWindowW, GUITHREADINFO, GWL_EXSTYLE, GetDlgItem,
    GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
    IDOK, IsIconic, IsWindowVisible, PostMessageW, SW_MINIMIZE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOZORDER, SendMessageW, SetWindowPos, ShowWindow, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
};
use windows::core::w;

use crate::dialog::{CLASS, GRACE};
use crate::own_desktop::OwnDesktop;
use crate::own_desktop_tests::{ALONE, desktop_of, this_thread};

/// What a second thread saw of the question while the first asked.
#[derive(Debug)]
pub(super) struct Looked {
    visible: bool,
    /// Marked as above the other windows, and as never activated.
    above: bool,
    /// Its thread has an active window, or one with the keyboard.
    active: bool,
    in_front: bool,
    /// After what the thread did: still there, shown, not minimised and
    /// where and as large as it was.
    unchanged: bool,
}

pub(super) fn place(window: HWND) -> RECT {
    let mut place = RECT::default();
    // SAFETY: the pointer is to `place`, which the call fills; it stays as
    // it is for a window that is gone.
    _ = unsafe { GetWindowRect(window, &raw mut place) };
    place
}

pub(super) fn on_screen(window: HWND) -> bool {
    // SAFETY: both calls take the handle by value and only look.
    unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() }
}

/// Waits for the question on the desktop of the calling thread, lets the
/// time pass in which a press is ignored anyway, and looks at it.
pub(super) fn question_there() -> (HWND, Looked) {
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
            visible: on_screen(found),
            above: style & asked == asked,
            active: !gui.hwndActive.is_invalid() || !gui.hwndFocus.is_invalid(),
            in_front: GetForegroundWindow() == found,
            unchanged: false,
        }
    };
    (found, looked)
}

/// Does to the question what any program can: a click in the middle of OK,
/// posted and then sent; the message that presses a real button, sent to
/// OK; and the keys that press one.
fn answers(question: HWND) {
    // SAFETY: every message carries numbers and no pointer, the handles are
    // taken by value, and each pointer is to a local the call fills.
    unsafe {
        let ok = GetDlgItem(Some(question), IDOK.0).expect("the question has OK");
        let ok_at = place(ok);
        let mut middle = POINT {
            x: (ok_at.left + ok_at.right) / 2,
            y: (ok_at.top + ok_at.bottom) / 2,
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

/// What the second thread does in one round, and what the question is to
/// answer then.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Round {
    /// Nothing sent is an answer: it stays to its deadline.
    Answers,
    /// A request to close it is a no.
    Closes,
    /// One that is no longer on the screen as shown is not asked.
    Minimises,
    Shrinks,
}

/// No mouse reaches that desktop, so nothing here is a person's click.
#[test]
#[ignore = "makes a desktop of its own and shows offhand's question there four times, with its sound"]
fn on_a_desktop_of_its_own_the_question_takes_no_message_for_an_answer_and_stays_as_shown() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let persons = desktop_of(this_thread());
    let own = OwnDesktop::make().expect("Windows makes a desktop and puts this thread on it");
    assert_ne!(desktop_of(this_thread()), persons, "this thread asks there");
    let desktop = own.handle().0 as usize;
    let wait = Duration::from_millis(2500);
    for round in [
        Round::Answers,
        Round::Closes,
        Round::Minimises,
        Round::Shrinks,
    ] {
        let second = std::thread::spawn(move || {
            // SAFETY: the handle is open until `own` is dropped, after this
            // thread has ended, and the thread has no window yet.
            unsafe { SetThreadDesktop(HDESK(desktop as *mut c_void)) }
                .expect("the second thread joins the desktop");
            let (question, mut looked) = question_there();
            let before = place(question);
            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            match round {
                Round::Answers => answers(question),
                Round::Closes => {
                    // SAFETY: the message carries numbers and no pointer.
                    unsafe { PostMessageW(Some(question), WM_CLOSE, WPARAM(0), LPARAM(0)) }
                        .expect("it is posted");
                }
                // SAFETY: both calls take the handle and numbers by value.
                Round::Minimises => _ = unsafe { ShowWindow(question, SW_MINIMIZE) },
                // SAFETY: as above.
                Round::Shrinks => unsafe { SetWindowPos(question, None, 0, 0, 40, 20, flags) }
                    .expect("Windows sizes it"),
            }
            sleep(Duration::from_millis(300));
            looked.unchanged = on_screen(question) && place(question) == before;
            looked
        });
        let started = Instant::now();
        let answer = crate::dialog::ask("A test of offhand. It closes itself.", wait);
        let waited = started.elapsed();
        let looked = second.join().expect("the second thread ends");
        assert!(looked.visible && looked.above, "{round:?}: {looked:?}");
        assert!(!looked.active && !looked.in_front, "{round:?}: {looked:?}");
        match round {
            Round::Answers => {
                assert!(looked.unchanged, "{round:?}: it stayed as it was shown");
                assert_eq!(answer, Ok(Answer::TimedOut), "{round:?}");
                assert!(waited >= wait, "{round:?}: to its deadline: {waited:?}");
                assert!(
                    waited < wait + Duration::from_secs(1),
                    "{round:?}: {waited:?}"
                );
            }
            Round::Closes => {
                assert_eq!(answer, Ok(Answer::No), "{round:?}");
                assert!(waited < wait, "{round:?}: {waited:?}");
            }
            Round::Minimises | Round::Shrinks => {
                let code = answer.as_ref().map_err(|error| error.code);
                assert_eq!(code, Err(ErrorCode::Io), "{round:?}: {answer:?}");
                assert!(waited < wait, "{round:?}: {waited:?}");
            }
        }
        // SAFETY: both strings are constants that end in a zero.
        let left = unsafe { FindWindowW(CLASS, w!("offhand")) };
        assert!(left.is_err(), "{round:?}: nothing is left there");
        println!(
            "RAN: on {:?} a program did {round:?} to the question, which was {looked:?}; it \
             answered {answer:?} after {} ms",
            desktop_of(this_thread()),
            waited.as_millis()
        );
    }
    drop(own);
    assert_eq!(desktop_of(this_thread()), persons, "the thread is back");
}

/// How many questions are on the desktop of the calling thread.
fn questions() -> usize {
    let mut found = 0;
    // SAFETY: both strings are constants that end in a zero, and a handle
    // that names no window makes the call fail.
    unsafe {
        let mut next = FindWindowExW(None, None, CLASS, w!("offhand"));
        while let Ok(question) = next {
            found += 1;
            next = FindWindowExW(None, Some(question), CLASS, w!("offhand"));
        }
    }
    found
}

/// Three threads ask at nearly the same time, as three offhands would. The
/// second waits for the first and is then shown for the rest of its own
/// time; the third has less time than the first takes and is never shown.
#[test]
#[ignore = "makes a desktop of its own and shows offhand's question there twice, with its sound"]
fn questions_asked_at_once_are_shown_one_after_the_other() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let own = OwnDesktop::make().expect("Windows makes a desktop and puts this thread on it");
    let desktop = own.handle().0 as usize;
    let join = move || {
        // SAFETY: the handle is open until `own` is dropped, after each
        // thread has ended, and the thread has no window yet.
        unsafe { SetThreadDesktop(HDESK(desktop as *mut c_void)) }
            .expect("the thread joins the desktop");
    };
    let millis = Duration::from_millis;
    let asks = move |wait: Duration| {
        std::thread::spawn(move || {
            join();
            sleep(millis(300));
            let started = Instant::now();
            let answer = crate::dialog::ask("A test of offhand. It closes itself.", wait);
            (answer, started.elapsed())
        })
    };
    let (second, third) = (asks(millis(3000)), asks(millis(600)));
    let counting = std::thread::spawn(move || {
        join();
        let started = Instant::now();
        let mut most = 0;
        while started.elapsed() < millis(3700) {
            most = most.max(questions());
            sleep(millis(10));
        }
        most
    });
    let first = crate::dialog::ask("A test of offhand. It closes itself.", millis(1500));
    let (second, second_took) = second.join().expect("the second thread ends");
    let (third, third_took) = third.join().expect("the third thread ends");
    let most = counting.join().expect("the counting thread ends");

    assert_eq!(most, 1, "never two questions on the screen");
    assert_eq!(first, Ok(Answer::TimedOut));
    assert_eq!(second, Ok(Answer::TimedOut), "shown after the first");
    assert!(second_took >= millis(3000), "its own time: {second_took:?}");
    assert!(second_took < millis(3500), "and no more: {second_took:?}");
    assert_eq!(third, Ok(Answer::TimedOut), "its turn never came");
    assert!(
        third_took >= millis(600) && third_took < millis(1100),
        "{third_took:?}"
    );
    assert_eq!(questions(), 0, "nothing is left there");
    println!(
        "RAN: three threads asked at once; at most {most} question was on the screen; the \
         second answered {second:?} after {} ms and the third, never shown, {third:?} after {} ms",
        second_took.as_millis(),
        third_took.as_millis()
    );
}
