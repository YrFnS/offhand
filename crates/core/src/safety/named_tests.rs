//! What the gate says of a line that calls its element by name, before
//! anybody has looked the name up: a dry run with no screen shows this.

use super::{Decision, check};
use crate::actions::parse_line;
use crate::config::Config;

/// Why `line` is asked about, or None when it is let through.
fn reason(line: &str) -> Option<String> {
    let rules = Config::default().risk_rules().unwrap();
    match check(&parse_line(line).unwrap(), None, None, &rules) {
        Decision::Confirm(reason) => Some(reason),
        Decision::Allow => None,
    }
}

#[test]
fn a_name_that_holds_a_risk_word_is_asked_about() {
    for line in [
        r#"click "Send""#,
        r#"click button "Delete all""#,
        r#"click "حذف""#,
        r#"check "Pay now""#,
        r#"expand "Sign out""#,
        r#"set "Delete after" "a week""#,
        // Either end of a drag.
        r#"drag "Delete all" "Inbox""#,
        r#"drag "Inbox" "Delete all""#,
        r#"drag #4 "Delete all""#,
        // A real run finds these under the name without the mark.
        r#"click "S&end""#,
        r#"click button "&Delete""#,
        r#"drag "Inbox" "S&end""#,
        r#"set combobox "Action" "S&end""#,
        // And these are two words with the mark and one without it.
        r#"click "Print&Send""#,
    ] {
        let why = reason(line).unwrap_or_else(|| panic!("{line} is let through"));
        assert!(why.contains("matches the risk word"), "{line}: {why}");
    }
}

#[test]
fn a_value_that_may_be_an_option_is_judged_unless_the_role_says_it_is_none() {
    for (line, asked) in [
        (r#"set "Action" "Delete all""#, true),
        (r#"set combobox "Action" "Delete all""#, true),
        (r#"set field "Subject" "Delete all""#, false),
        (r#"set "Action" "Archive""#, false),
    ] {
        assert_eq!(reason(line).is_some(), asked, "{line}");
    }
}

#[test]
fn text_for_a_card_field_is_asked_about_by_its_name() {
    for line in [
        r#"set "Card number" "x""#,
        r#"set field "Security code" "x""#,
        r#"set combobox "Card number" "x""#,
    ] {
        assert!(reason(line).is_some(), "{line}");
    }
}

#[test]
fn a_harmless_name_is_let_through() {
    for line in [
        r#"click "Save draft""#,
        r#"set "To" "sam""#,
        r#"drag "Inbox" "Archive""#,
        r#"focus "Send""#,
        r#"wait "Sent""#,
    ] {
        assert_eq!(reason(line), None, "{line}");
    }
}
