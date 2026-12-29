//! Tests for `held`, over what UI Automation reported of System
//! Information and of Character Map on Windows 11.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_DataItemControlTypeId, UIA_EditControlTypeId,
    UIA_ListItemControlTypeId, UIA_SliderControlTypeId, UIA_TitleBarControlTypeId,
    UIA_TreeItemControlTypeId,
};

use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, ES_PASSWORD, WINDOW_STYLE, WS_CHILD, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use super::TreeReader;
use super::held::{Held, VALUE_UNITS, asked, content, cut, of_window, said};
use crate::com::ComApartment;
use crate::mapping::Properties;

/// An element without the Value pattern, as a row of a list view is.
fn plain() -> Properties {
    Properties {
        enabled: true,
        keyboard_focusable: true,
        selected: Some(false),
        ..Properties::default()
    }
}

/// An element with the Value pattern.
fn valued(read_only: bool) -> Properties {
    Properties {
        value_read_only: Some(read_only),
        ..plain()
    }
}

/// What the query answers for an element without the Value pattern: its
/// description.
fn described(description: &str) -> Held {
    Held {
        value: None,
        described: Some(description.to_owned()),
    }
}

/// A window that is a text field with "made-up" in it, which no person sees.
pub(super) struct Field(pub HWND);

/// Held by a test for as long as it has a reader: Windows refuses to start
/// UI Automation on two threads of a process at the same moment.
pub(super) fn one_reader() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Field {
    pub fn new(style: i32) -> Self {
        Self(made(
            w!("made-up"),
            WINDOW_STYLE(style as u32) | WS_POPUP,
            None,
        ))
    }
}

/// A text field with `text` in it, in the window `parent` when it is a part.
/// It takes no focus, and one that is no part is far outside every display.
pub(super) fn made(text: PCWSTR, style: WINDOW_STYLE, parent: Option<HWND>) -> HWND {
    made_of(w!("EDIT"), text, style, parent)
}

/// As `made`, a window of the class `class`.
pub(super) fn made_of(
    class: PCWSTR,
    text: PCWSTR,
    style: WINDOW_STYLE,
    parent: Option<HWND>,
) -> HWND {
    let place = if parent.is_some() { 0 } else { -30_000 };
    // SAFETY: the strings are literals that end in a zero, and every other
    // argument is a value or none.
    let made = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class,
            text,
            style,
            place,
            place,
            90,
            30,
            parent,
            None,
            None,
            None,
        )
    };
    made.expect("Windows makes the field")
}

impl Drop for Field {
    fn drop(&mut self) {
        // SAFETY: the window is this thread's own.
        _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn a_window_that_is_a_password_field_is_not_asked_what_it_holds() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let held = |style| {
        let field = Field::new(style);
        // SAFETY: the reader's objects are live, and the window is there.
        let (window, tree) = unsafe {
            let window = reader.automation.ElementFromHandle(field.0);
            let window = window.expect("the field is an element");
            let tree = window.BuildUpdatedCache(&reader.tree_request);
            (window, tree.expect("the field is read"))
        };
        let requests = (&reader.holdings_request, &reader.joined_request);
        let (holdings, joined) = of_window(&window, &tree, requests).expect("the field answers");
        // Every element has a runtime id: the request is the one it was.
        assert_eq!(joined, None);
        holdings
    };
    let plain: Vec<_> = held(0).into_values().map(|held| held.value).collect();
    assert_eq!(plain, [Some("made-up".to_owned())]);
    assert!(held(ES_PASSWORD).is_empty());
}

#[test]
fn what_is_inside_a_password_field_is_not_asked_what_it_holds() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    // A window with a text field beside a password field, which has another
    // text field in it that is not marked as a password.
    // UI Automation lists only the parts that show.
    let window = Field(made(w!("made-up"), WS_POPUP | WS_VISIBLE, None));
    let part = |text, style: i32, parent| {
        let style = WINDOW_STYLE(style as u32) | WS_CHILD | WS_VISIBLE;
        made(text, style, Some(parent))
    };
    let _beside = part(w!("beside"), 0, window.0);
    let secret = part(w!("secret"), ES_PASSWORD, window.0);
    let _inside = part(w!("inside"), 0, secret);
    // SAFETY: the reader's objects are live, and the window is there.
    let (element, tree) = unsafe {
        let element = reader.automation.ElementFromHandle(window.0);
        let element = element.expect("the window is an element");
        let tree = element.BuildUpdatedCache(&reader.tree_request);
        (element, tree.expect("the window is read"))
    };
    let ask = reader.to_ask(window.0, &tree, &[]);
    let ask = ask.expect("the tree says what to ask");
    let holdings = reader.holdings((window.0, &element), &tree, &ask);
    let (holdings, _) = holdings.expect("the fields answer");
    let mut held: Vec<_> = holdings.into_values().filter_map(|one| one.value).collect();
    held.sort();
    assert_eq!(held, ["beside", "made-up"]);
}

#[test]
fn a_row_of_a_report_list_holds_its_other_columns() {
    // The row "System Type" of System Information's list, whose columns
    // are "Item" and "Value".
    let row = content(
        UIA_ListItemControlTypeId,
        "Win32",
        &plain(),
        described("Value: x64-based PC"),
    );
    assert_eq!(row.as_deref(), Some("Value: x64-based PC"));
    // A grid's row is a row too.
    let grid_row = content(
        UIA_DataItemControlTypeId,
        "",
        &plain(),
        described("Size: 4 KB, Type: Text"),
    );
    assert_eq!(grid_row.as_deref(), Some("Size: 4 KB, Type: Text"));
}

#[test]
fn a_value_as_long_as_one_can_be_is_taken_for_the_start_of_a_text() {
    let held = |units| Held {
        value: Some("\u{e9}".repeat(units)),
        described: None,
    };
    let (few, most) = (*VALUE_UNITS.start(), *VALUE_UNITS.end());
    for units in VALUE_UNITS {
        assert!(cut(&valued(false), &held(units)), "{units}");
    }
    // What says its value by itself can have a longer one, which is whole.
    for units in [0, 80, few - 1, most + 1, 10_008] {
        assert!(!cut(&valued(false), &held(units)), "{units}");
    }
    let password = Properties {
        password: true,
        ..valued(false)
    };
    assert!(!cut(&password, &held(few)));
    assert!(!cut(&plain(), &described("Size: 4 KB")));
}

#[test]
fn a_row_with_one_column_holds_nothing() {
    // An item of a plain list is described by nothing: it gets no value,
    // not an empty one.
    let item = content(UIA_ListItemControlTypeId, "Win32", &plain(), described(""));
    assert_eq!(item, None);
    let nothing_read = Held::default();
    assert_eq!(
        content(UIA_ListItemControlTypeId, "Win32", &plain(), nothing_read),
        None
    );
    // And a value answered for an element without the Value pattern is
    // not its value.
    let stray = Held {
        value: Some(String::new()),
        described: Some(String::new()),
    };
    assert_eq!(
        content(UIA_ListItemControlTypeId, "Win32", &plain(), stray),
        None
    );
}

#[test]
fn a_description_of_what_is_no_row_is_not_its_value() {
    // The Close button of a title bar: help, not content.
    let help = described("Closes the window");
    assert_eq!(
        content(UIA_ButtonControlTypeId, "Win32", &plain(), help),
        None
    );
    // A title bar has the Value pattern and a description: its value is
    // the pattern's.
    let title_bar = Held {
        value: Some("System Information".to_owned()),
        described: Some("Displays the name of the window".to_owned()),
    };
    let title = content(UIA_TitleBarControlTypeId, "Win32", &valued(true), title_bar);
    assert_eq!(title.as_deref(), Some("System Information"));
}

#[test]
fn the_value_pattern_comes_first_and_keeps_its_content_rule() {
    // A row that has the pattern holds what the pattern answers, empty or
    // not, as before.
    let row = Held {
        value: Some("Arial".to_owned()),
        described: Some("Size: 4 KB".to_owned()),
    };
    let held = content(UIA_ListItemControlTypeId, "Win32", &valued(true), row);
    assert_eq!(held.as_deref(), Some("Arial"));
    let empty = Held {
        value: Some(String::new()),
        described: Some("Size: 4 KB".to_owned()),
    };
    let held = content(UIA_ListItemControlTypeId, "Win32", &valued(true), empty);
    assert_eq!(held.as_deref(), Some(""));
    // A tree item of System Information: the pattern answers its level.
    let level = Held {
        value: Some("2".to_owned()),
        described: Some(String::new()),
    };
    let item = content(UIA_TreeItemControlTypeId, "Win32", &valued(false), level);
    assert_eq!(item.as_deref(), Some("2"));
    // Character Map's rich-edit field still loses its paragraph mark.
    let field = Held {
        value: Some("hello\r".to_owned()),
        described: None,
    };
    let text = content(UIA_EditControlTypeId, "Win32", &valued(false), field);
    assert_eq!(text.as_deref(), Some("hello"));
}

#[test]
fn nothing_is_held_inside_a_password_field() {
    for properties in [plain(), valued(false)] {
        let inside = Properties {
            password: true,
            ..properties
        };
        for control_type in [UIA_ListItemControlTypeId, UIA_EditControlTypeId] {
            let held = Held {
                value: Some("secret".to_owned()),
                described: Some("Value: secret".to_owned()),
            };
            assert!(!asked(control_type, &inside), "{control_type:?}");
            assert_eq!(
                content(control_type, "Win32", &inside, held),
                None,
                "{control_type:?}"
            );
        }
    }
}

#[test]
fn only_an_element_that_may_hold_something_costs_a_request() {
    assert!(asked(UIA_ListItemControlTypeId, &plain()));
    assert!(asked(UIA_DataItemControlTypeId, &plain()));
    assert!(asked(UIA_EditControlTypeId, &valued(false)));
    assert!(asked(UIA_ButtonControlTypeId, &valued(true)));
    assert!(!asked(UIA_ButtonControlTypeId, &plain()));
    assert!(!asked(UIA_TreeItemControlTypeId, &plain()));
}

#[test]
fn a_slider_holds_the_number_its_range_says() {
    let slider = Properties {
        range: true,
        ..plain()
    };
    let held = Held {
        value: Some("2.5".to_owned()),
        described: None,
    };
    assert!(asked(UIA_SliderControlTypeId, &slider));
    let shown = content(UIA_SliderControlTypeId, "WPF", &slider, held);
    assert_eq!(shown.as_deref(), Some("2.5"));
}

#[test]
fn a_cell_that_only_msaa_knows_the_text_of_holds_that_text() {
    let text = |text: &str| Some(text.to_owned());
    // A cell of a table of Windows Forms before .NET Framework 4.8, and what
    // it says when it is empty.
    for shown in ["Baghdad", "(null)"] {
        let described = said(text(""), text(shown));
        let held = Held {
            value: text(""),
            described,
        };
        let cell = content(UIA_DataItemControlTypeId, "WinForm", &plain(), held.clone());
        assert_eq!(cell.as_deref(), Some(shown));
        // No other element's is told: a tree's item has its level there.
        let other = content(UIA_TreeItemControlTypeId, "WinForm", &plain(), held);
        assert_eq!(other, None);
    }
    // The columns of a system list stay what they were.
    assert_eq!(said(text("Value: PC"), text("x")), text("Value: PC"));
    assert_eq!(said(text(""), text("")), None);
    assert_eq!(said(None, None), None);
}
