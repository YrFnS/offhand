//! What a program can post or send to the question to move it, size it,
//! open a menu of it or hold its thread, and what that does to the
//! person's pointer: nothing.
//!
//! A window that hands such a message to Windows is put into a mode of
//! Windows' own, which takes the mouse, changes the pointer's shape and
//! does not look at the question's deadline. The pointer is one for the
//! whole session, so that reaches the person even from a window on a
//! desktop of the agent's own.
//!
//! Each test shows the question once, for seven seconds and with its
//! sound, while a second thread posts and sends, and a third, on the
//! person's desktop, reads the pointer. Neither moves the pointer or
//! presses a key. A test that finds the question held ends the whole test
//! program, which lets the pointer go. They are ignored by default; run
//! one by hand with
//! `cargo test -p offhand-windows --lib held_tests -- --ignored --nocapture`
//! and leave the mouse alone while it runs: the pointer is to stay where
//! it is.

use std::ffi::c_void;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use offhand_core::platform::Answer;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::StationsAndDesktops::{HDESK, SetThreadDesktop};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GUITHREADINFO, GW_CHILD, GW_HWNDNEXT, GetClassNameW,
    GetGUIThreadInfo, GetWindow, GetWindowThreadProcessId, HTBOTTOMRIGHT, HTCAPTION, HTCLOSE,
    HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTSYSMENU, HTVSCROLL, PostMessageW, SC_CONTEXTHELP,
    SC_HSCROLL, SC_KEYMENU, SC_MAXIMIZE, SC_MINIMIZE, SC_MOUSEMENU, SC_MOVE, SC_RESTORE, SC_SIZE,
    SC_VSCROLL, SMTO_ABORTIFHUNG, SW_PARENTCLOSING, SendMessageTimeoutW, WM_CANCELMODE,
    WM_CONTEXTMENU, WM_ENTERMENULOOP, WM_ENTERSIZEMOVE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP,
    WM_SETCURSOR, WM_SHOWWINDOW, WM_SYSCHAR, WM_SYSCOMMAND, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::core::w;

use super::shown_tests::{on_screen, place, question_there};
use super::watching_tests::{MODES, watch};
use crate::dialog::CLASS;
use crate::own_desktop::OwnDesktop;
use crate::own_desktop_tests::{ALONE, desktop_of, this_thread};

/// How long the question is asked for, and how long after that a thread
/// that is still in `ask` is taken for held.
const WAIT: Duration = Duration::from_secs(7);
const HELD: Duration = Duration::from_secs(3);

fn class(window: HWND) -> String {
    let mut name = [0_u16; 64];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
}

/// The question's own parts, and the other windows of its thread, which
/// Windows makes for a thread that has a window.
fn others(question: HWND, thread: u32) -> Vec<(String, HWND)> {
    let mut found = Vec::new();
    // SAFETY: a handle that names no window makes each call fail.
    unsafe {
        let mut next = GetWindow(question, GW_CHILD);
        while let Ok(part) = next {
            found.push((format!("its part {}", found.len() + 1), part));
            next = GetWindow(part, GW_HWNDNEXT);
        }
        let mut next = FindWindowExW(None, None, None, None);
        while let Ok(window) = next {
            if window != question && GetWindowThreadProcessId(window, None) == thread {
                found.push((format!("its thread's window {:?}", class(window)), window));
            }
            next = FindWindowExW(None, Some(window), None, None);
        }
    }
    found
}

/// Everything that is tried, as what it is called, the window it goes to,
/// and the message. What would move, size, minimise, maximise or hide a
/// window; open a menu of it, by the mouse and by the keys; and scroll it
/// or ask for help with it, which Windows does in a loop of its own.
fn tries(question: HWND, thread: u32) -> Vec<(String, HWND, u32, usize, isize)> {
    let at = place(question);
    let (x, y) = ((at.left + at.right) / 2, (at.top + at.bottom) / 2);
    let point = ((y as u16 as isize) << 16) | x as u16 as isize;
    let window = question.0 as usize;
    // Alt is down, as Windows says it of a key with Alt.
    let alt = 1 << 29;
    let commands = [
        ("move", SC_MOVE),
        ("size", SC_SIZE),
        ("minimise", SC_MINIMIZE),
        ("maximise", SC_MAXIMIZE),
        ("restore", SC_RESTORE),
        ("open the menu by mouse", SC_MOUSEMENU),
        ("scroll down", SC_VSCROLL),
        ("scroll across", SC_HSCROLL),
        ("help", SC_CONTEXTHELP),
    ];
    let presses = [
        ("title bar", HTCAPTION),
        ("left edge", HTLEFT),
        ("corner", HTBOTTOMRIGHT),
        ("minimise button", HTMINBUTTON),
        ("maximise button", HTMAXBUTTON),
        ("close button", HTCLOSE),
        ("menu button", HTSYSMENU),
        ("scroll bar", HTVSCROLL),
    ];
    let mut tries = Vec::new();
    let mut add = |what: String, to, message, w: usize, l: isize| {
        tries.push((what, to, message, w, l));
    };
    for (name, command) in commands {
        add(
            format!("the command to {name}"),
            question,
            WM_SYSCOMMAND,
            command as usize,
            0,
        );
    }
    let menu = SC_KEYMENU as usize;
    add(
        "the command for the menu by Alt and Space".into(),
        question,
        WM_SYSCOMMAND,
        menu,
        32,
    );
    for (name, part) in presses {
        add(
            format!("a press on a {name}"),
            question,
            WM_NCLBUTTONDOWN,
            part as usize,
            point,
        );
    }
    let caption = HTCAPTION as usize;
    let rest = [
        (
            "a double click on a title bar",
            WM_NCLBUTTONDBLCLK,
            caption,
            point,
        ),
        (
            "a right press on a title bar",
            WM_NCRBUTTONDOWN,
            caption,
            point,
        ),
        (
            "a right release on a title bar",
            WM_NCRBUTTONUP,
            caption,
            point,
        ),
        ("a request for its menu", WM_CONTEXTMENU, window, point),
        ("the start of a move", WM_ENTERSIZEMOVE, 0, 0),
        ("the start of a menu", WM_ENTERMENULOOP, 0, 0),
        ("Alt and Space, as a key", WM_SYSKEYDOWN, 0x20, alt),
        ("Alt and Space, as a letter", WM_SYSCHAR, 0x20, alt),
        ("Alt alone, let go", WM_SYSKEYUP, 0x12, 0),
        ("F10 with Alt", WM_SYSKEYDOWN, 0x79, alt),
        ("F10", WM_KEYDOWN, 0x79, 0),
        (
            "a parent that closes",
            WM_SHOWWINDOW,
            0,
            SW_PARENTCLOSING.0 as isize,
        ),
        (
            "a pointer on a left edge",
            WM_SETCURSOR,
            window,
            (WM_MOUSEMOVE << 16 | HTLEFT) as isize,
        ),
        (
            "a pointer on a title bar",
            WM_SETCURSOR,
            window,
            (WM_MOUSEMOVE << 16 | caption as u32) as isize,
        ),
        ("a press of the mouse", WM_LBUTTONDOWN, 1, 0),
        ("a move of the mouse, held", WM_MOUSEMOVE, 1, 0),
        ("a release of the mouse", WM_LBUTTONUP, 0, 0),
        ("an end of its modes", WM_CANCELMODE, 0, 0),
    ];
    for (name, message, w, l) in rest {
        add(name.to_owned(), question, message, w, l);
    }
    for (name, other) in others(question, thread) {
        add(
            format!("the command to move, to {name}"),
            other,
            WM_SYSCOMMAND,
            SC_MOVE as usize,
            0,
        );
        add(
            format!("the command to size, to {name}"),
            other,
            WM_SYSCOMMAND,
            SC_SIZE as usize,
            0,
        );
        add(
            format!("a press on a title bar, to {name}"),
            other,
            WM_NCLBUTTONDOWN,
            caption,
            point,
        );
        add(
            format!("a request for its menu, to {name}"),
            other,
            WM_CONTEXTMENU,
            window,
            point,
        );
    }
    tries
}

/// What the question looks like to its own desktop.
fn looks(question: HWND, thread: u32) -> (bool, RECT, Vec<(bool, RECT)>) {
    let parts = others(question, thread).into_iter();
    let parts = parts.map(|(_, part)| (on_screen(part), place(part)));
    (on_screen(question), place(question), parts.collect())
}

/// Posts and then sends each of `tries`, and after each one reads what the
/// question's thread is in. It gives how many it tried and what was wrong,
/// which it also prints at once, for a run that does not end.
fn tries_all(question: HWND) -> (usize, Vec<String>) {
    // SAFETY: the call takes the handle by value and only looks.
    let thread = unsafe { GetWindowThreadProcessId(question, None) };
    let tries = tries(question, thread);
    let before = looks(question, thread);
    let mut wrong = Vec::new();
    for sent in [false, true] {
        for (what, to, message, w, l) in &tries {
            let (w, l) = (WPARAM(*w), LPARAM(*l));
            let mut state = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as u32,
                ..GUITHREADINFO::default()
            };
            // SAFETY: every message carries numbers and no pointer; one
            // that is sent to a thread that does not answer is given up
            // on. The last pointer is to `state`, whose first field holds
            // its size.
            unsafe {
                if sent {
                    SendMessageTimeoutW(*to, *message, w, l, SMTO_ABORTIFHUNG, 200, None);
                } else {
                    PostMessageW(Some(*to), *message, w, l).expect("it is posted");
                }
                sleep(Duration::from_millis(30));
                GetGUIThreadInfo(thread, &raw mut state).expect("Windows says what it is in");
            }
            let modes = state.flags.0 & MODES;
            let captured = !state.hwndCapture.is_invalid() || !state.hwndMoveSize.is_invalid();
            let unchanged = looks(question, thread) == before;
            if modes != 0 || captured || !unchanged {
                let how = if sent { "sent" } else { "posted" };
                let found = format!(
                    "{what}, {how}: modes {modes:#x}, has the mouse: {captured}, as it was \
                     shown: {unchanged}"
                );
                println!("WRONG: {found}");
                wrong.push(found);
            }
        }
    }
    (2 * tries.len(), wrong)
}

fn nothing_reaches_the_pointer(own: bool) {
    static STOP: AtomicBool = AtomicBool::new(false);
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    STOP.store(false, Ordering::Relaxed);
    let persons = desktop_of(this_thread());
    let watching = watch(&STOP, WAIT + HELD);
    let desktop = own.then(|| OwnDesktop::make().expect("Windows makes a desktop"));
    let asked_on = desktop_of(this_thread());
    assert_eq!(asked_on != persons, own, "this thread asks on {asked_on:?}");
    let join = desktop.as_ref().map(|desktop| desktop.handle().0 as usize);
    let trying = spawn(move || {
        if let Some(desktop) = join {
            // SAFETY: the handle is open until `desktop` is dropped, after
            // this thread has ended, and the thread has no window yet.
            unsafe { SetThreadDesktop(HDESK(desktop as *mut c_void)) }
                .expect("the second thread joins the desktop");
        }
        let (question, _) = question_there();
        tries_all(question)
    });
    let started = Instant::now();
    let answer = crate::dialog::ask("A test of offhand. It closes itself.", WAIT);
    let waited = started.elapsed();
    let (tried, wrong) = trying.join().expect("the second thread ends");
    STOP.store(true, Ordering::Relaxed);
    let (watched_on, read) = watching.join().expect("the watching thread ends");
    // SAFETY: both strings are constants that end in a zero.
    let left = unsafe { FindWindowW(CLASS, w!("offhand")) };
    drop(desktop);

    println!(
        "RAN: the question was asked on {asked_on:?} and the pointer read on {watched_on:?}; \
         {tried} messages were posted or sent; it answered {answer:?} after {} ms; the pointer, \
         at each change:",
        waited.as_millis()
    );
    for (at, pointer) in &read {
        println!("  {at} ms: {pointer:?}");
    }
    assert_eq!(
        watched_on, persons,
        "the pointer was read on the person's desktop"
    );
    assert!(left.is_err(), "nothing is left where it was asked");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(answer, Ok(Answer::TimedOut), "nothing sent is an answer");
    assert!(waited >= WAIT, "it stayed to its deadline: {waited:?}");
    assert!(waited < WAIT + Duration::from_millis(500), "{waited:?}");
    let first = read[0].1;
    for (at, pointer) in &read {
        assert!(
            !pointer.moving,
            "at {at} ms the pointer had a shape for moving"
        );
        let same = (pointer.at, pointer.held_to, pointer.captured, pointer.modes)
            == (first.at, first.held_to, first.captured, first.modes);
        assert!(
            same,
            "at {at} ms the pointer was {pointer:?}, and first {first:?}"
        );
    }
}

#[test]
#[ignore = "makes a desktop of its own and shows offhand's question there, with its sound; it \
            reads the real pointer, so leave the mouse alone"]
fn on_a_desktop_of_its_own_nothing_posted_or_sent_to_the_question_reaches_the_pointer() {
    nothing_reaches_the_pointer(true);
}

#[test]
#[ignore = "shows offhand's question on the real desktop for seven seconds, with its sound; it \
            reads the real pointer, so leave the mouse alone"]
fn on_the_persons_desktop_nothing_posted_or_sent_to_the_question_reaches_the_pointer() {
    nothing_reaches_the_pointer(false);
}
