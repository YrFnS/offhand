//! A reason repeats an element's name at a bounded length, whatever the
//! screen holds.

use super::{Decision, check};
use crate::actions::parse_line;
use crate::config::Config;
use crate::perception::{Capabilities, Element, Role, State};

/// Why a click on a button called `name` is asked about.
fn reason(name: &str) -> String {
    let button = Element {
        id: 1,
        depth: 0,
        role: Role::Button,
        name: name.to_owned(),
        value: None,
        state: State::default(),
        bounds: None,
        capabilities: Capabilities::default(),
    };
    let rules = Config::default().risk_rules().unwrap();
    match check(
        &parse_line("click #1").unwrap(),
        Some(&button),
        None,
        &rules,
    ) {
        Decision::Confirm(reason) => reason,
        Decision::Allow => panic!("a click on {name:?} should need approval"),
    }
}

#[test]
fn a_name_of_characters_that_are_escaped_makes_no_longer_reason() {
    // Sixty characters of the name used to be kept and then escaped, eight
    // characters for each of these: the reason ran to 476 characters.
    let hostile = format!("{} send", "\u{202e}".repeat(55));
    let seven = r"\u{202e}".repeat(7);
    assert_eq!(
        reason(&hostile),
        format!("\"{seven}…\" matches the risk word `send`")
    );
    // A character that takes no space is one the question escapes, so the
    // reason counts it as its escape too.
    let hidden = format!("{} send", "\u{200b}".repeat(50));
    let seven = r"\u{200b}".repeat(7);
    assert_eq!(
        reason(&hidden),
        format!("\"{seven}…\" matches the risk word `send`")
    );
    // A bell is escaped in five characters, so twelve of them fit.
    let bells = format!("{} send", "\u{7}".repeat(200));
    let twelve = r"\u{7}".repeat(12);
    assert_eq!(
        reason(&bells),
        format!("\"{twelve}…\" matches the risk word `send`")
    );
}

#[test]
fn a_name_is_cut_at_sixty_characters_and_never_inside_an_escape() {
    // 58 letters, then an escape of 8: two more characters are left, and
    // the escape does not go in by halves.
    let name = format!("send {}\u{202e}tail", "x".repeat(53));
    assert_eq!(
        reason(&name),
        format!("\"send {}…\" matches the risk word `send`", "x".repeat(53))
    );
    // A printable name is cut as it always was, and one that fits is not.
    let long = format!("send {}", "x".repeat(100));
    assert_eq!(
        reason(&long),
        format!("\"send {}…\" matches the risk word `send`", "x".repeat(55))
    );
    let exact = format!("send {}", "x".repeat(55));
    assert_eq!(
        reason(&exact),
        format!("\"{exact}\" matches the risk word `send`")
    );
}
