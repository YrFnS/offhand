//! Tests for `look` that need no window on a screen. What a page on
//! screen shows is looked at by the ignored test `tests/own_long_page.rs`.

use std::time::Duration;

use windows::Win32::UI::WindowsAndMessaging::{ES_PASSWORD, SetWindowTextW};
use windows::core::w;

use super::TreeReader;
use super::held::{Held, Holdings, of_window};
use super::held_tests::{Field, one_reader};
use super::joined::Joined;
use super::look::{holds, of_tree};
use crate::com::ComApartment;

#[test]
fn a_read_keeps_of_an_element_without_an_id_what_a_look_reads_of_it() {
    // The header of a column in a table of Windows Forms, which has no
    // runtime id: the answer for what it holds was joined to it by its place.
    let city = Held {
        value: Some("City".to_owned()),
        described: None,
    };
    let own = || Ok(city.clone());
    let (holdings, nothing) = (Holdings::new(), Joined::default());
    let joined = Joined {
        held: Some(city.clone()),
        ..Joined::default()
    };
    let read = holds(None, Some((&holdings, &joined)), || {
        panic!("a read asks nothing")
    });
    let look = holds(None, None, own);
    // The look after the read compares the two, and they are the same.
    assert_eq!(
        (read.clone(), look),
        (Ok(Some(city.clone())), Ok(Some(city.clone())))
    );
    // One that nothing was joined to is still told apart by that look.
    assert_eq!(holds(None, Some((&holdings, &nothing)), own), Ok(None));
    // One with an id has what the answer has for that id, and nothing else.
    let button = vec![42, 7];
    let by_id = Holdings::from([(button.clone(), city.clone())]);
    let with_id = |holdings| holds(Some(&button), Some((holdings, &joined)), own);
    assert_eq!(with_id(&by_id), Ok(Some(city.clone())));
    assert_eq!(with_id(&holdings), Ok(None));
}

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
        let (holdings, joined) = holdings.expect("the field answers");
        let shown = of_tree(&tree, (&holdings, &joined), &[]);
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
