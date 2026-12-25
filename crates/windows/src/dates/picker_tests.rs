//! Pickers of the system's own in a window of the test. Not for Wine, whose
//! picker takes no key without the focus.

use std::cell::RefCell;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::{UIA_ComboBoxControlTypeId, UIA_PaneControlTypeId};
use windows::Win32::UI::Controls::{
    DATETIMEPICK_CLASS, DTN_DATETIMECHANGE, DTS_SHOWNONE, DTS_TIMEFORMAT, GDT_VALID,
    ICC_DATE_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, NMDATETIMECHANGE, NMHDR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_WNDPROC, SetWindowLongPtrW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_NOTIFY, WS_CHILD, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::moment::Wanted;
use super::moment_tests::at;
use super::picker::{Picker, moment};
use super::turning::{Step, turn};
use crate::dates::{control_type, is_picker};
use crate::mapping::{Properties, Setting, capabilities};

thread_local! {
    /// The dates that the window around the picker of this thread heard of.
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn hears(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NOTIFY {
        // SAFETY: the notice points to its own kind of structure, each of
        // which begins with an `NMHDR`, and lives as long as this call.
        unsafe {
            if (*(l.0 as *const NMHDR)).code == DTN_DATETIMECHANGE {
                let news = &*(l.0 as *const NMDATETIMECHANGE);
                let date = (news.dwFlags == GDT_VALID).then(|| moment(&news.st).to_string());
                HEARD.with_borrow_mut(|heard| heard.push(date.unwrap_or_default()));
            }
        }
    }
    // SAFETY: the arguments are the ones Windows gave this call.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// A picker of the system's in a window that is never shown.
struct Shown(HWND, HWND);

impl Shown {
    fn new(style: u32) -> Self {
        let make = |class: PCWSTR, style, parent| {
            // SAFETY: the class is a literal that ends in a zero, and a window
            // of another program is no part of the call.
            let made = unsafe {
                let ex = WINDOW_EX_STYLE(0);
                CreateWindowExW(
                    ex, class, None, style, 0, 0, 200, 30, parent, None, None, None,
                )
            };
            made.expect("Windows makes the window")
        };
        let classes = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_DATE_CLASSES,
        };
        // SAFETY: `classes` says its own size and outlives the call.
        let ready = unsafe { InitCommonControlsEx(&raw const classes) };
        assert!(ready.as_bool(), "Windows has the date picker");
        let around = make(w!("STATIC"), WS_POPUP, None);
        // SAFETY: the window is this thread's own, and `hears` is a window
        // procedure that hands on what it is not asked for.
        unsafe { SetWindowLongPtrW(around, GWLP_WNDPROC, hears as *const () as isize) };
        let picker = make(
            DATETIMEPICK_CLASS,
            WS_CHILD | WINDOW_STYLE(style),
            Some(around),
        );
        Self(around, picker)
    }

    /// Sets it as a line does, from `first`, and gives what was said and what
    /// was heard of it.
    fn set(&self, first: Option<&str>, text: &str) -> (Option<String>, Vec<String>) {
        let picker = Picker::open(self.1, Duration::from_secs(3)).expect("it is asked");
        let first = picker.take(Step::Hold(first.map(at))).expect("it answers");
        assert!(
            HEARD.take().is_empty(),
            "it says nothing of a date it is given"
        );
        let wanted = Wanted::parse(text).expect("a text that a picker takes");
        let kind = picker.kind().expect("it says what it is");
        let said = turn(first, wanted, kind, |step| picker.take(step)).expect("it answers");
        (said, HEARD.take())
    }

    fn holds(&self) -> String {
        let picker = Picker::open(self.1, Duration::from_secs(3)).expect("it is asked");
        super::moment::told(picker.read().expect("it answers").moment)
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        // SAFETY: the window is this thread's own, and the picker is in it.
        _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn a_picker_of_the_system_takes_a_date_and_its_window_hears_of_it() {
    let shown = Shown::new(0);
    assert!(is_picker(shown.1.0 as isize as i32));
    assert!(!is_picker(shown.0.0 as isize as i32));
    assert!(!is_picker(0));
    for to in ["2027-03-14", "2028-02-29", "2027-01-31", "2027-12-31"] {
        let (said, heard) = shown.set(Some("2026-05-06T07:08"), to);
        assert_eq!(said, None, "{to}: {heard:?}");
        assert_eq!(shown.holds(), format!("{to}T07:08:00"));
        assert_eq!(heard.last(), Some(&shown.holds()), "{heard:?}");
        assert!(heard.len() <= 3, "{heard:?}");
    }
    let (said, heard) = shown.set(Some("2026-05-06T07:08"), "07:30");
    assert!(said.expect("it is refused").contains("shows no time"));
    assert!(heard.is_empty());
    assert_eq!(shown.holds(), "2026-05-06T07:08:00");
}

#[test]
fn a_picker_of_the_system_takes_a_time_and_ticks_its_box() {
    let time = Shown::new(DTS_TIMEFORMAT);
    let (said, heard) = time.set(Some("2026-05-06T07:08"), "19:30");
    assert_eq!(
        (said, time.holds()),
        (None, "2026-05-06T19:30:00".to_owned())
    );
    assert_eq!(heard.last(), Some(&time.holds()));

    let boxed = Shown::new(DTS_SHOWNONE);
    let (said, heard) = boxed.set(None, "07:30");
    assert!(
        said.expect("it is refused")
            .contains("no date while its box")
    );
    assert!(heard.is_empty());
    assert_eq!(boxed.holds(), "no date");
    let (said, heard) = boxed.set(None, "2027-01-31");
    assert_eq!(
        (said, boxed.holds()),
        (None, "2027-01-31T00:00:00".to_owned())
    );
    assert_eq!(heard.last(), Some(&boxed.holds()));
}

#[test]
fn a_picker_is_a_combo_box_that_is_written_in() {
    let pane = UIA_PaneControlTypeId;
    assert_eq!(control_type(pane, Setting::Date), UIA_ComboBoxControlTypeId);
    assert_eq!(control_type(pane, Setting::Nothing), pane);
    let picker = capabilities(&Properties {
        setting: Setting::Date,
        ..Properties::default()
    });
    assert!(picker.set_value && !picker.chosen && !picker.option_or_text);
}
