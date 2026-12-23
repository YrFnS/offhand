//! Tests for `open_list` that need no open list. What a window with one
//! reads as is looked at by the ignored tests `tests/own_lists.rs` and
//! `tests/own_open_lists.rs`.

use std::time::Duration;

use super::TreeReader;
use super::held_tests::{Field, one_reader};
use super::open_list::{MOST, Open};
use crate::com::ComApartment;
use crate::until_modal::timed_out;

#[test]
fn a_read_in_parts_asks_for_nothing_more_once_its_time_is_over() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let mut reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let field = Field::new(0);
    let mut read = |most| reader.in_parts(field.0, &Open::default(), &mut 1, &[], most);
    let late = read(Duration::ZERO).expect_err("no time is left");
    assert!(timed_out(&late), "{late}");
    read(MOST).expect("the field is read");
}
