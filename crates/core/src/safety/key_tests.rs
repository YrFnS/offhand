//! A key that makes a character is judged like `type` in a password field.

use super::{Decision, RiskRules, check};
use crate::actions::parse_line;
use crate::config::Config;
use crate::perception::{Capabilities, Element, Role, State};

fn element(name: &str, password: bool) -> Element {
    Element {
        id: 1,
        depth: 0,
        role: Role::TextField,
        name: name.to_owned(),
        value: None,
        state: State {
            password,
            ..State::default()
        },
        bounds: None,
        capabilities: Capabilities::default(),
    }
}

fn decide(line: &str, element: &Element) -> Decision {
    let rules: RiskRules = Config::default().risk_rules().unwrap();
    check(&parse_line(line).unwrap(), Some(element), None, &rules)
}

#[test]
fn a_key_that_makes_a_character_into_a_password_field_needs_approval() {
    let field = element("Password", true);
    for line in [
        "key a",
        "key shift+a",
        "key 1*3",
        "key space",
        "key a enter",
    ] {
        assert_eq!(
            decide(line, &field),
            Decision::Confirm("types into a password field".to_owned()),
            "{line}"
        );
    }
    for line in [
        "key enter",
        "key tab",
        "key backspace",
        "key ctrl+a",
        "key esc*2",
    ] {
        assert!(!asks(line, &field), "{line}");
    }
    assert!(!asks("key a", &element("Name", false)));
}

fn asks(line: &str, element: &Element) -> bool {
    matches!(decide(line, element), Decision::Confirm(_))
}
