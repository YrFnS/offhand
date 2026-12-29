//! What an action says of an app that is busy for longer than a request may
//! take, on a desktop of offhand's own: the read before it, a step of a
//! scroll and a text for the field of a combo box each end in time, and say
//! whether anything was asked of the element. `own_modal` has the read of
//! one element and the plain set. Ignored by default; run one at a time by
//! name, with
//! `cargo test -p offhand-windows --test own_busy -- --ignored --exact
//! a_scroll_step_that_times_out_says_it_may_have_been_done --nocapture`.
//!
//! The window is a stand-in's (`own_stand_in`). Nothing comes onto the
//! person's screen, and nothing posts input.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_stand_in;

use std::time::{Duration, Instant};

use offhand_core::actions::Direction;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform};
use own_stand_in::{Desk, REQUEST};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CBS_DROPDOWN, CreateWindowExW, DefWindowProcW, DispatchMessageW, GW_CHILD, GetMessageW,
    GetWindow, HMENU, MSG, RegisterClassW, SB_VERT, SCROLLINFO, SIF_PAGE, SIF_RANGE,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND, WM_SETTEXT, WM_VSCROLL, WNDCLASSW,
    WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::w;

/// How long the stand-in is busy: longer than three requests may take.
const BUSY: Duration = Duration::from_secs(12);
const SLOW_FIELD: usize = 1;
const COMBO: usize = 2;
/// `EN_CHANGE` of winuser.h.
const EN_CHANGE: usize = 0x300;

/// The window's own: a change of the slow field and a step of its scroll
/// bar each keep the app for `BUSY`.
extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let slow_field = message == WM_COMMAND && w.0 == (EN_CHANGE << 16 | SLOW_FIELD);
    if slow_field || message == WM_VSCROLL {
        std::thread::sleep(BUSY);
        return LRESULT(0);
    }
    // SAFETY: the arguments are the ones Windows gave.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// The field inside the combo box: taking a text keeps the app for `BUSY`.
extern "system" fn slow_text(
    field: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_SETTEXT {
        std::thread::sleep(BUSY);
    }
    // SAFETY: the arguments are the ones Windows gave.
    unsafe { DefSubclassProc(field, message, w, l) }
}

/// Not a test: what the copy of this program runs. Alone it does nothing.
#[test]
#[ignore = "the stand-in the other tests start"]
fn stand_in_window() {
    if !own_stand_in::joins() {
        return;
    }
    // SAFETY: the class name and the procedures live as long as the process,
    // and every string is a literal or outlives its call.
    unsafe {
        let instance = GetModuleHandleW(None).expect("this program's module");
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: w!("OffhandBusyStandIn"),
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
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_VSCROLL;
        let at = [40, 40, 400, 300];
        let main = make(class.lpszClassName, w!("stand-in"), style, at, None, 0);
        // A scroll bar that has somewhere to go.
        let range = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE,
            nMax: 100,
            nPage: 10,
            ..Default::default()
        };
        SetScrollInfo(main, SB_VERT, &raw const range, true);
        let controls = [
            // Each label names the control that follows it.
            (w!("STATIC"), w!("Slow field"), 0, 0),
            (w!("EDIT"), w!(""), 0, SLOW_FIELD),
            (w!("STATIC"), w!("Choice"), 0, 0),
            // A combo box that can be typed in.
            (w!("COMBOBOX"), w!(""), CBS_DROPDOWN as u32, COMBO),
        ];
        let mut combo = HWND::default();
        for (y, (class, name, style, id)) in (0..).step_by(35).zip(controls) {
            let style = WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE;
            combo = make(class, name, style, [20, 10 + y, 150, 30], Some(main), id);
        }
        let field = GetWindow(combo, GW_CHILD).expect("the combo box has a field");
        assert!(SetWindowSubclass(field, Some(slow_text), 1, 0).as_bool());
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

/// Acts on the element of that role and name `times` over, with no read of
/// the window in between, and prints how long each took and what it said.
fn acts(
    desk: &mut Desk,
    (role, name): (Role, &str),
    action: &ElementAction,
    times: usize,
) -> Vec<(Duration, Error)> {
    let element = desk.element(desk.window, role, name);
    let mut act = || {
        let started = Instant::now();
        let said = desk.platform.act(element, action);
        let took = started.elapsed();
        println!("{action:?} on {role:?} {name:?}: {took:?}, {said:?}");
        let said = said.expect_err("the app is busy for longer than a request may take");
        (took, said)
    };
    (0..times).map(|_| act()).collect()
}

/// Whether `said` is that the app gave no answer in time, and that the
/// action may have been done all the same.
fn given_up(said: &Error) -> (bool, bool) {
    let in_time = said.code == ErrorCode::Io && said.message.contains("did not answer in time");
    (in_time, said.message.contains("may have been done"))
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn an_action_on_a_busy_app_ends_at_its_first_read_with_nothing_asked() {
    let mut desk = Desk::new();
    let set = ElementAction::SetValue("text".to_owned());
    // The change handler sleeps from here on, and the set is given up.
    let said = acts(&mut desk, (Role::TextField, "Slow field"), &set, 2);
    desk.end();
    let [(_, first), (took, second)] = &said[..] else {
        panic!("two actions: {said:?}");
    };
    assert_eq!(given_up(first), (true, true), "{first:?}");
    // The read before the action was not answered, or was not asked for of a
    // window that Windows calls hung by then: either way no action went out.
    assert_eq!(second.code, ErrorCode::Io, "{second:?}");
    assert!(!given_up(second).1, "{second:?}");
    assert!(*took < REQUEST * 3 / 2, "the read waited for the handler");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_scroll_step_that_times_out_says_it_may_have_been_done() {
    let mut desk = Desk::new();
    let down = ElementAction::Scroll {
        direction: Direction::Down,
        amount: 1,
    };
    let said = acts(&mut desk, (Role::Window, "stand-in"), &down, 1);
    desk.end();
    let (took, said) = &said[0];
    assert_eq!(given_up(said), (true, true), "{said:?}");
    assert!(*took < REQUEST * 3 / 2, "the step waited for the handler");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_text_for_a_combo_box_that_times_out_says_it_may_have_been_done() {
    let mut desk = Desk::new();
    let set = ElementAction::SetValue("typed".to_owned());
    // UI Automation's call and the two messages after it: three requests.
    let said = acts(&mut desk, (Role::TextField, "Choice"), &set, 1);
    desk.end();
    let (took, said) = &said[0];
    assert_eq!(given_up(said), (true, true), "{said:?}");
    assert!(*took < REQUEST * 7 / 2, "the set waited for the handler");
}
