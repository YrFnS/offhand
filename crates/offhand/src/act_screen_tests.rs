//! What `offhand act` says of the screen after lines that acted: the last
//! line of its text, which the MCP tool `act` ends with too, and `screen`
//! in `--json`.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::session::Screen;
use serde_json::{Value, json};

use crate::act::{screen_json, screen_line};

/// The line and the JSON of `screen`, which always holds the same three
/// members.
fn said(screen: &Screen) -> (Option<String>, Value) {
    (screen_line(screen), screen_json(screen))
}

fn json(state: &str, looks: u32, error: Value) -> Value {
    json!({ "state": state, "looks": looks, "error": error })
}

#[test]
fn a_batch_that_did_not_look_says_nothing_of_the_screen() {
    let nothing = (None, json("not_looked", 0, Value::Null));
    assert_eq!(said(&Screen::NotLooked), nothing);
}

#[test]
fn a_batch_that_found_every_element_already_as_asked_says_so() {
    let line = "nothing to change: each element already was as its line asks".to_owned();
    let already = (Some(line), json("already", 0, Value::Null));
    assert_eq!(said(&Screen::Already), already);
}

#[test]
fn a_change_is_said_with_the_look_that_saw_it() {
    let line = "screen changed, seen at look 2".to_owned();
    let changed = (Some(line), json("changed", 2, Value::Null));
    assert_eq!(said(&Screen::Changed { looks: 2 }), changed);
}

#[test]
fn no_change_is_said_with_the_looks_that_saw_none() {
    let line = |looks: &str| Some(format!("no screen change seen in {looks}"));
    let unchanged = |looks| json("unchanged", looks, Value::Null);
    let one = (line("1 look"), unchanged(1));
    assert_eq!(said(&Screen::Unchanged { looks: 1 }), one);
    let three = (line("3 looks"), unchanged(3));
    assert_eq!(said(&Screen::Unchanged { looks: 3 }), three);
}

#[test]
fn a_window_that_was_not_read_is_said_with_the_error_and_forges_no_line() {
    // A message can repeat text from the screen.
    let error = Error::new(ErrorCode::Io, "the app hung\nran 9 lines");
    let line = "screen not read after 2 looks: io: the app hung\\u{a}ran 9 lines";
    let hung = json!({ "code": "io", "message": "the app hung\nran 9 lines" });
    let unknown = (Some(line.to_owned()), json("unknown", 2, hung));
    assert_eq!(said(&Screen::Unknown { looks: 2, error }), unknown);
}
