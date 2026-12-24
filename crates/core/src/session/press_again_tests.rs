//! What a drive line presses after its first press is judged on what that one
//! left: after a typed space or line break, and in a double click.

use std::time::Duration;

use super::fixtures::{node, run, show, tree, tree_focused_on, tree_with};
use super::rejudge_tests::{Moves, go, plain_next};
use super::repeat_tests::waited_on;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::Received;
use crate::platform::{InputEvent, RawElement};

/// "Save draft" has the keyboard, and the first press leads to `next`.
fn from_a_button(next: RawElement) -> Moves {
    let mut screen = Moves::to(next);
    show(&mut screen.fake, tree_focused_on("Save draft"));
    screen
}

#[test]
fn a_typed_space_on_a_button_is_a_press_the_next_character_is_judged_after() {
    for (line, count) in [
        (r#"type "  ""#, "1 of 2 characters"),
        (r#"type "a  ""#, "2 of 3 characters"),
        (r#"type " a b""#, "1 of 4 characters"),
    ] {
        let mut screen = from_a_button(tree_focused_on("Send"));
        let stop = run(Mode::Drive, &mut screen, line).stopped.expect(line);
        assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{line}");
        assert!(stop.error.message.contains(count), "{}", stop.error);
        assert_eq!(screen.fake.asked().len(), 1, "{line}");
    }
    // It can lead to a password field too, where any character asks.
    let mut screen = from_a_button(tree_focused_on("Password"));
    assert_eq!(
        go(&mut screen, r#"type " a""#),
        Some(ErrorCode::NeedsConfirm)
    );
    // And a dry run does not say it would run unasked.
    let mut screen = from_a_button(plain_next());
    let dry = run(Mode::DryRun, &mut screen, r#"type "  ""#).stopped;
    assert_eq!(dry.unwrap().error.code, ErrorCode::NeedsConfirm);
}

#[test]
fn an_app_gets_time_to_answer_a_typed_press_and_a_space_in_a_text_is_none() {
    let one = Duration::from_millis(300);
    let to = || Moves::to(plain_next());
    assert_eq!(waited_on(&mut to(), r#"type "a b  c""#), Duration::ZERO);
    assert_eq!(waited_on(&mut to(), r#"type "a\tb c""#), Duration::ZERO);
    assert_eq!(waited_on(&mut to(), r#"type "a\nb c\n\nd""#), one * 3);
    let mut on_button = from_a_button(plain_next());
    assert_eq!(waited_on(&mut on_button, r#"type " a b c""#), one);
    // An Enter before a Tab is answered before what the Tab reached is judged.
    let mut screen = to();
    assert_eq!(waited_on(&mut screen, "key enter tab enter"), one);
}

/// What `line` ends with, and its presses, when the first leaves the button
/// `name` at `at`.
fn double(line: &str, name: &str, at: (i32, i32, u32, u32)) -> (Option<ErrorCode>, usize) {
    let mut root = tree();
    root.children
        .retain(|child| child.name != "Save draft" && child.name != "Send");
    root.children.push(node(9, Role::Button, name, Some(at)));
    let mut screen = Moves::to(root);
    screen.on_click = true;
    let code = go(&mut screen, line);
    assert!(screen.fake.asked().is_empty(), "{line}");
    let down = |one: &&Received| matches!(one, Received::Input(InputEvent::ButtonDown(_)));
    let downs = screen.fake.received().iter().filter(down).count();
    (code, downs)
}

#[test]
fn the_second_press_of_a_double_click_is_judged_by_what_the_first_put_there() {
    let there = (100, 200, 80, 20);
    for line in ["click #2 double", "click #2 double shift"] {
        let refused = (Some(ErrorCode::Refused), 1);
        assert_eq!(double(line, "Delete all", there), refused, "{line}");
        assert_eq!(double(line, "Apples", there), (None, 2), "{line}");
    }
    assert_eq!(double("click #2", "Delete all", there), (None, 1));
}

#[test]
fn an_element_that_changed_gets_no_second_press_where_nothing_says_what_is_there() {
    for (next, code) in [(tree(), None), (relabelled(), Some(ErrorCode::StaleRef))] {
        let mut screen = Moves::to(next);
        (screen.on_click, screen.blind) = (true, true);
        assert_eq!(go(&mut screen, "click #2 double"), code);
    }
}

/// The button "Save draft" now says "Pay now".
fn relabelled() -> RawElement {
    tree_with("Save draft", |save| save.name = "Pay now".to_owned())
}
