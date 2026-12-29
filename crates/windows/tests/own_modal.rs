//! What a press, or a set value, says when the app's handler opens a modal
//! box, or takes long, on a desktop of offhand's own. A press of a Win32
//! control returns at once, apart from its handler. A set value waits for
//! the field's change handler, and `until_modal` ends that wait at the box.
//! Ignored by default; run one at a time by name, with
//! `cargo test -p offhand-windows --test own_modal -- --ignored --exact
//! a_press_that_opens_a_modal_box_ends_as_done --nocapture`.
//!
//! The window is a stand-in's (`own_stand_in`). Nothing comes onto the
//! person's screen, and nothing posts input.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;
mod own_stand_in;

use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement};
use own_desk::{all, find, wait_for};
use own_stand_in::{Desk, REQUEST};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HMENU, MB_OK, MSG, MessageBoxW,
    RegisterClassW, SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND,
    WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::w;

/// How long the slow button's handler takes.
const SLOW: Duration = Duration::from_secs(6);
const BOX_BUTTON: usize = 1;
const SLOW_BUTTON: usize = 2;
const CHECK: usize = 3;
const RADIO: usize = 4;
const FIELD: usize = 5;
const SLOW_FIELD: usize = 6;
/// `EN_CHANGE` and `BS_AUTOCHECKBOX`, `BS_AUTORADIOBUTTON` of winuser.h.
const EN_CHANGE: usize = 0x300;
const CHECK_STYLE: u32 = 0x3;
const RADIO_STYLE: u32 = 0x9;

extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (id, code) = (w.0 & 0xffff, w.0 >> 16);
    // A click of a button, or a change of the field's text.
    let opens = matches!(id, BOX_BUTTON | CHECK | RADIO) && code == 0;
    let opens = opens || (id == FIELD && code == EN_CHANGE);
    match (message, id) {
        (WM_COMMAND, _) if opens => {
            // SAFETY: the strings are literals that end in a zero.
            unsafe { MessageBoxW(Some(window), w!("Sure?"), w!("modal"), MB_OK) };
            LRESULT(0)
        }
        (WM_COMMAND, SLOW_BUTTON) => {
            std::thread::sleep(SLOW);
            // SAFETY: `l` is the button that sent the command.
            _ = unsafe { SetWindowTextW(HWND(l.0 as *mut _), w!("slept")) };
            LRESULT(0)
        }
        (WM_COMMAND, SLOW_FIELD) if code == EN_CHANGE => {
            // Asleep still when a read follows the set that was given up.
            std::thread::sleep(2 * SLOW);
            LRESULT(0)
        }
        // SAFETY: the arguments are the ones Windows gave.
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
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
            lpszClassName: w!("OffhandModalStandIn"),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&raw const class), 0);
        let make = |class, name, style: WINDOW_STYLE, at: [i32; 4], parent, id: usize| {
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
        let main = make(
            w!("OffhandModalStandIn"),
            w!("stand-in"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            [40, 40, 400, 300],
            None,
            0,
        );
        let controls = [
            (w!("BUTTON"), w!("Box"), 0, BOX_BUTTON),
            (w!("BUTTON"), w!("Slow"), 0, SLOW_BUTTON),
            (w!("BUTTON"), w!("Check"), CHECK_STYLE, CHECK),
            (w!("BUTTON"), w!("Radio"), RADIO_STYLE, RADIO),
            // The label names the field that follows it.
            (w!("STATIC"), w!("Field"), 0, 0),
            (w!("EDIT"), w!(""), 0, FIELD),
            (w!("STATIC"), w!("Slow field"), 0, 0),
            (w!("EDIT"), w!(""), 0, SLOW_FIELD),
        ];
        for (y, (class, name, style, id)) in (0..).step_by(35).zip(controls) {
            let style = WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE;
            make(class, name, style, [20, 10 + y, 100, 30], Some(main), id);
        }
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn windows_tells_each_element_by_an_identity_that_a_second_read_has_too() {
    let mut desk = Desk::new();
    let mut read = || {
        let root = desk.platform.snapshot(desk.window).expect("it is read");
        let told = |element: &RawElement| element.identity.expect("Windows gives one");
        all(&root).into_iter().map(told).collect::<Vec<_>>()
    };
    let (first, second) = (read(), read());
    desk.end();
    assert_eq!(first, second);
    let mut apart = first.clone();
    apart.sort_unstable();
    apart.dedup();
    assert_eq!(apart.len(), first.len(), "two elements share one");
    println!("RAN: {} elements, each with an identity", first.len());
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_press_that_opens_a_modal_box_ends_as_done() {
    let mut desk = Desk::new();
    // By Invoke, by Toggle and by SelectionItem.
    let pressed = [
        (Role::Button, "Box"),
        (Role::CheckBox, "Check"),
        (Role::RadioButton, "Radio"),
    ]
    .map(|(role, name)| desk.opens_a_box(role, name, &ElementAction::Press));
    desk.end();
    for (took, said) in pressed {
        assert_eq!(said, Ok(()));
        assert!(took < REQUEST / 2, "the press waited for the box: {took:?}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_set_value_that_opens_a_modal_box_ends_as_done() {
    let mut desk = Desk::new();
    let set = ElementAction::SetValue("text".to_owned());
    let (took, said) = desk.opens_a_box(Role::TextField, "Field", &set);
    let root = desk
        .platform
        .snapshot(desk.window)
        .expect("the window is read");
    let value = find(&root, Role::TextField, "Field").value;
    desk.end();
    assert_eq!(value.as_deref(), Some("text"));
    assert_eq!(said, Ok(()));
    assert!(took < REQUEST / 2, "the set waited for the box: {took:?}");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_press_does_not_wait_for_a_slow_handler() {
    let mut desk = Desk::new();
    let started = Instant::now();
    let (took, said) = desk.act(Role::Button, "Slow", &ElementAction::Press);
    let slept = wait_for(|| {
        let root = desk.platform.snapshot(desk.window).ok()?;
        let named = |e: &&offhand_core::platform::RawElement| e.name == "slept";
        own_desk::all(&root).into_iter().find(named).map(|_| ())
    });
    let ran = started.elapsed().as_secs_f64();
    println!("  the handler had run to its end {ran:.1} s after the press");
    desk.end();
    assert_eq!(said, Ok(()));
    assert!(slept.is_some(), "the press did not reach the button");
    assert!(took < REQUEST / 2, "{took:?}");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_set_value_that_times_out_says_it_may_have_been_done() {
    let mut desk = Desk::new();
    let set = ElementAction::SetValue("text".to_owned());
    let (_, said) = desk.act(Role::TextField, "Slow field", &set);
    // The field had taken the text before its handler went to sleep.
    let taken = wait_for(|| {
        let root = desk.platform.snapshot(desk.window).ok()?;
        let value = find(&root, Role::TextField, "Slow field").value.clone();
        (value.as_deref() == Some("text")).then_some(())
    });
    desk.end();
    let said = said.expect_err("the handler takes longer than a request may");
    assert!(said.message.contains("may have been done"), "{said:?}");
    assert!(taken.is_some(), "the field did not take the text");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_read_after_a_set_value_that_timed_out_ends_in_time_too() {
    let mut desk = Desk::new();
    let field = desk.element(desk.window, Role::TextField, "Slow field");
    let set = ElementAction::SetValue("text".to_owned());
    let set = desk.platform.act(field, &set);
    // The field came out of a read of all its window, and its app sleeps on.
    let started = Instant::now();
    let read = desk.platform.element(field);
    let took = started.elapsed();
    println!(
        "the read after the set took {took:?}: {:?}",
        read.as_ref().err()
    );
    desk.end();
    set.expect_err("the handler takes longer than a request may");
    let read = read.expect_err("the app is asleep still");
    assert!(read.message.contains("did not answer in time"), "{read:?}");
    assert!(took < REQUEST * 3 / 2, "the read waited for the handler");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_read_that_says_its_app_gave_no_answer_in_time_has_waited_that_time() {
    let mut desk = Desk::new();
    let button = desk.element(desk.window, Role::Button, "Slow");
    let pressed = desk.platform.act(button, &ElementAction::Press);
    // Windows calls a window hung some 5 s after its app last took a message.
    std::thread::sleep(SLOW - Duration::from_millis(600));
    let started = Instant::now();
    let read = desk.platform.element(button);
    let took = started.elapsed();
    println!("the read of a window that Windows calls hung took {took:?}: {read:?}");
    desk.end();
    assert_eq!(pressed, Ok(()));
    if let Err(read) = read {
        assert!(took >= REQUEST, "{read:?} after {took:?}");
    }
}
