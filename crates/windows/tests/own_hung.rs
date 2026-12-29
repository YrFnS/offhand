//! What a read of one element and an action say of a window that Windows
//! calls hung, which it does some 5 s after the window's app last took a
//! message, on a desktop of offhand's own: nothing is asked of the app and
//! nothing is sent to it. Before that the app is only busy, and is waited
//! for as long as a request may take. Ignored by default; run one at a time
//! by name, with
//! `cargo test -p offhand-windows --test own_hung -- --ignored --exact
//! a_press_of_a_button_with_no_name_in_a_hung_window_is_not_sent --nocapture`.
//! The three of a hung window take some 8 s each, the three of a busy one
//! some 4 s.
//!
//! The window is a stand-in's (`own_stand_in`). Nothing comes onto the
//! person's screen, and nothing posts input.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_stand_in;

use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Platform};
use offhand_windows::WindowsPlatform;
use own_desk::{all, find, wait_for};
use own_stand_in::{Desk, REQUEST};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetDlgItem, GetMessageW, HMENU,
    IsHungAppWindow, MSG, RegisterClassW, SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE,
    WM_COMMAND, WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::w;

/// How long the stand-in takes no message: longer than Windows waits before
/// it calls a window hung.
const ASLEEP: Duration = Duration::from_secs(7);
const SLEEP: usize = 1;
const NO_NAME: usize = 2;
const FIELD: usize = 3;
const MARK: usize = 4;

/// The window's own: "Sleep" keeps the app for `ASLEEP`, and the button with
/// no name writes that it was pressed.
extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // A click of a button comes with its number alone.
    if message == WM_COMMAND && w.0 == SLEEP {
        std::thread::sleep(ASLEEP);
    } else if message == WM_COMMAND && w.0 == NO_NAME {
        // SAFETY: the window is this thread's, and the text is a literal.
        unsafe {
            let mark = GetDlgItem(Some(window), MARK as i32).expect("the window has a mark");
            SetWindowTextW(mark, w!("pressed")).expect("the mark takes a text");
        }
    }
    // SAFETY: the arguments are the ones Windows gave.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Not a test: what the copy of this program runs. Alone it does nothing.
#[test]
#[ignore = "the stand-in the other tests start"]
fn stand_in_window() {
    if !own_stand_in::joins() {
        return;
    }
    // SAFETY: the class name and the procedure live as long as the process,
    // and every string is a literal or outlives its call.
    unsafe {
        let instance = GetModuleHandleW(None).expect("this program's module");
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: w!("OffhandHungStandIn"),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&raw const class), 0);
        let make = |class, name, style, at: [i32; 4], parent, id: usize| {
            let [x, y, wide, high] = at;
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                name,
                style,
                x,
                y,
                wide,
                high,
                parent,
                (id != 0).then_some(HMENU(id as *mut _)),
                Some(instance.into()),
                None,
            )
            .expect("the window is made")
        };
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        let at = [40, 40, 400, 300];
        let main = make(class.lpszClassName, w!("stand-in"), style, at, None, 0);
        let controls = [
            (w!("BUTTON"), w!("Sleep"), SLEEP),
            // Neither has a text, nor a label before it: no name.
            (w!("BUTTON"), w!(""), NO_NAME),
            (w!("EDIT"), w!(""), FIELD),
            // After them, so that it names none.
            (w!("STATIC"), w!("idle"), MARK),
        ];
        for (y, (class, name, id)) in (0..).step_by(35).zip(controls) {
            let at = [20, 10 + y, 150, 30];
            make(class, name, WS_CHILD | WS_VISIBLE, at, Some(main), id);
        }
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

/// What `ask` said of the element of that role and name while the stand-in
/// slept, and how long it took: asked at once, or with `hung` once Windows
/// calls the window so. After a hung window, also what the mark reads once
/// the app takes messages again.
fn asleep(
    hung: bool,
    (role, name): (Role, &str),
    ask: impl FnOnce(&mut WindowsPlatform, ElementHandle) -> Result<String, Error>,
) -> (Duration, Result<String, Error>, Option<String>) {
    let mut desk = Desk::new();
    let read = wait_for(|| desk.platform.snapshot(desk.window).ok());
    let root = read.expect("the window is read");
    let element = find(&root, role, name).handle;
    let sleep = find(&root, Role::Button, "Sleep").handle;
    let window = HWND(desk.window.0 as *mut _);
    // SAFETY: the call takes the handle by value, whatever it names.
    let is_hung = || unsafe { IsHungAppWindow(window) }.as_bool();
    assert_eq!(desk.platform.act(sleep, &ElementAction::Press), Ok(()));
    let slept = Instant::now();
    if hung {
        wait_for(|| is_hung().then_some(())).expect("Windows calls the window hung");
        println!("Windows called the window hung after {:?}", slept.elapsed());
    }
    let started = Instant::now();
    let said = ask(&mut desk.platform, element);
    let took = started.elapsed();
    println!(
        "asked of {role:?} {name:?}, hung {}: {took:?}, {said:?}",
        is_hung()
    );
    let mark = hung.then(|| {
        // A read of all of the window says the same of it.
        let whole = desk.platform.snapshot(desk.window);
        refused(
            Duration::ZERO,
            whole.map(|_| "all of the window".to_owned()),
        );
        std::thread::sleep(ASLEEP.saturating_sub(slept.elapsed()));
        let awake = wait_for(|| desk.platform.snapshot(desk.window).ok());
        let awake = awake.expect("the app takes messages again");
        let mut texts = all(&awake).into_iter().filter(|now| now.role == Role::Text);
        let mark = texts.next().expect("the window has a mark").name.clone();
        println!("once the app took messages again, its mark read {mark:?}");
        mark
    });
    desk.end();
    (took, said, mark)
}

fn read(platform: &mut WindowsPlatform, element: ElementHandle) -> Result<String, Error> {
    platform.element(element).map(|now| now.name)
}

fn press(platform: &mut WindowsPlatform, element: ElementHandle) -> Result<String, Error> {
    let pressed = platform.act(element, &ElementAction::Press);
    pressed.map(|()| "pressed".to_owned())
}

fn set(platform: &mut WindowsPlatform, element: ElementHandle) -> Result<String, Error> {
    let set = platform.act(element, &ElementAction::SetValue("text".to_owned()));
    set.map(|()| "set".to_owned())
}

/// Holds that `said` is that Windows calls the window hung and that nothing
/// was sent, at once, with no word of a time or of having been done.
fn refused(took: Duration, said: Result<String, Error>) {
    let said = said.expect_err("nothing is asked of a hung window");
    assert_eq!(said.code, ErrorCode::Io, "{said:?}");
    assert!(said.message.contains("calls it hung"), "{said:?}");
    assert!(said.message.contains("nothing was sent"), "{said:?}");
    assert!(!said.message.contains("in time"), "{said:?}");
    assert!(!said.message.contains("may have been done"), "{said:?}");
    assert!(took < REQUEST / 2, "{took:?}");
}

/// Holds that `said` is that the app did not answer in the time a request
/// may take, after that time, and that nothing was asked of the element.
fn waited(took: Duration, said: Result<String, Error>) {
    let said = said.expect_err("the app is busy for longer than a request may take");
    assert_eq!(said.code, ErrorCode::Io, "{said:?}");
    assert!(said.message.contains("did not answer in time"), "{said:?}");
    assert!(!said.message.contains("may have been done"), "{said:?}");
    assert!(
        REQUEST * 9 / 10 < took && took < REQUEST * 3 / 2,
        "{took:?}"
    );
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_read_of_an_element_of_a_hung_window_says_so_and_reads_nothing() {
    let (took, said, _) = asleep(true, (Role::Button, "Sleep"), read);
    refused(took, said);
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_press_of_a_button_with_no_name_in_a_hung_window_is_not_sent() {
    let (took, said, mark) = asleep(true, (Role::Button, ""), press);
    refused(took, said);
    // The app took messages again, and no press was among them.
    assert_eq!(mark.as_deref(), Some("idle"));
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_set_of_a_field_with_no_name_in_a_hung_window_is_not_sent() {
    let (took, said, _) = asleep(true, (Role::TextField, ""), set);
    refused(took, said);
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_read_of_an_element_of_a_busy_window_waits_as_long_as_a_request_may() {
    let (took, said, _) = asleep(false, (Role::Button, "Sleep"), read);
    waited(took, said);
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_press_of_a_button_with_no_name_in_a_busy_window_waits_and_is_not_sent() {
    let (took, said, _) = asleep(false, (Role::Button, ""), press);
    waited(took, said);
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_set_of_a_field_with_no_name_in_a_busy_window_waits_and_is_not_sent() {
    let (took, said, _) = asleep(false, (Role::TextField, ""), set);
    waited(took, said);
}
