//! Tests for `look` that need no window on a screen. What a page on
//! screen shows is looked at by the ignored test `tests/own_long_page.rs`.

use std::time::Duration;

use windows::Win32::UI::WindowsAndMessaging::{ES_PASSWORD, SetWindowTextW};
use windows::core::w;

use super::TreeReader;
use super::held::of_window;
use super::held_tests::{Field, one_reader};
use super::look::of_tree;
use crate::com::ComApartment;

#[test]
fn a_window_that_is_a_password_field_is_not_looked_at() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let mut reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let mut looked_at = |style| {
        let field = Field::new(style);
        // SAFETY: the reader's objects are live, and the window is there.
        let (window, tree) = unsafe {
            let window = reader.automation.ElementFromHandle(field.0);
            let window = window.expect("the field is an element");
            let tree = window.BuildUpdatedCache(&reader.tree_request);
            (window, tree.expect("the field is read"))
        };
        let holdings = of_window(&window, &tree, &reader.holdings_request);
        let shown = of_tree(&tree, &holdings.expect("the field answers"), &[]);
        let read = reader.read(field.0, &mut 1, &[], false);
        read.expect("the field is read");
        let moved = reader.moved(field.0, &[]);
        let kept = shown.expect("the field is read").is_some();
        (kept, moved.expect("the field answers"))
    };
    assert_eq!(looked_at(0), (true, Some(false)));
    assert_eq!(looked_at(ES_PASSWORD), (false, None));
}

#[test]
fn a_look_sees_that_a_field_holds_another_text_and_then_that_it_rests() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let mut reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let field = Field::new(0);
    let read = reader.read(field.0, &mut 1, &[], false);
    read.expect("the field is read");
    // SAFETY: the window is this thread's own, and the text is a literal
    // that ends in a zero.
    unsafe { SetWindowTextW(field.0, w!("another")) }.expect("the field takes a text");
    let mut moved = || reader.moved(field.0, &[]).expect("the field answers");
    assert_eq!((moved(), moved()), (Some(true), Some(false)));
}
