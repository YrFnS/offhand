//! A key that makes a character is judged like `type` in a password field,
//! and which pages take posted keys.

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
        "key /",
        "key shift+/",
        "key ctrl+alt+/",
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
        "key ctrl+/",
        "key esc*2",
    ] {
        assert!(!asks(line, &field), "{line}");
    }
    assert!(!asks("key a", &element("Name", false)));
}

#[test]
fn a_shortcut_with_a_punctuation_key_is_a_risk_when_it_is_listed() {
    let keys = ["ctrl+/".to_owned(), "ctrl+shift+=".to_owned()];
    let rules = RiskRules::new(&[], &keys, &[]).unwrap();
    for (line, asked) in [
        ("key ctrl+/", true),
        ("key a ctrl+shift+=*2", true),
        ("key /", false),
        ("key ctrl+=", false),
    ] {
        let line = parse_line(line).unwrap();
        let says = check(&line, None, None, &rules);
        assert_eq!(matches!(says, Decision::Confirm(_)), asked, "{line}");
    }
}

#[test]
fn enter_and_space_press_a_button_whatever_key_is_held() {
    let named = |name: &str, role: Role| {
        let mut on = element(name, false);
        on.role = role;
        on
    };
    let (send, save) = (
        named("Send", Role::Button),
        named("Save draft", Role::Button),
    );
    for line in [
        "key enter",
        "key shift+enter",
        "key shift+space",
        "key ctrl+space",
        "key ctrl+shift+enter",
        "key ctrl+shift+space",
        "key alt+enter",
        "key alt+shift+enter",
        "key alt+space",
    ] {
        assert!(asks(line, &send), "{line}");
        assert!(!asks(line, &save), "{line}");
    }
    assert!(!asks("key shift+tab", &send));
    // In a text they are a line break and a space.
    for role in [Role::TextField, Role::Document] {
        let text = named("Send a message", role);
        for line in [
            "key shift+enter",
            "key alt+enter",
            "key shift+space",
            "key ctrl+space",
        ] {
            assert!(!asks(line, &text), "{line} in a {role:?}");
        }
        // Enter with Ctrl sends in many apps, and Shift beside it no less.
        for line in ["key enter", "key ctrl+shift+enter", "key meta+shift+enter"] {
            assert!(asks(line, &text), "{line} in a {role:?}");
        }
    }
}

#[test]
fn set_on_a_field_only_the_keyboard_writes_is_judged_as_the_keys_it_is() {
    let field = |name: &str, typed: bool| {
        let mut field = element(name, false);
        field.capabilities.typed = typed;
        field
    };
    let rules = RiskRules::new(
        &["send".to_owned()],
        &["ctrl+a".to_owned(), "delete".to_owned()],
        &[],
    );
    let (listed, usual) = (rules.unwrap(), Config::default().risk_rules().unwrap());
    for (name, line, rules, asked) in [
        ("Send to", r#"set #1 "Sam Ali""#, &usual, true),
        ("Send to", r#"set #1 "Sam""#, &usual, false),
        ("To", r#"set #1 "Sam Ali""#, &usual, false),
        ("To", r#"set #1 """#, &usual, false),
        // The person listed a key that it presses.
        ("To", r#"set #1 "Sam""#, &listed, true),
    ] {
        let line = parse_line(line).unwrap();
        let says = |typed| check(&line, Some(&field(name, typed)), None, rules);
        assert_eq!(matches!(says(true), Decision::Confirm(_)), asked, "{line}");
        assert_eq!(says(false), Decision::Allow, "{line}");
    }
}

#[test]
fn set_on_a_list_that_is_typed_into_is_judged_by_the_option_too() {
    let mut list = element("Action", false);
    list.capabilities.typed = true;
    // In a field that is no list the word chooses nothing.
    for (role, asked) in [(Role::ComboBox, true), (Role::TextField, false)] {
        list.role = role;
        assert_eq!(asks(r#"set #1 "Delete""#, &list), asked, "{role:?}");
        assert!(!asks(r#"set #1 "Sam""#, &list), "{role:?}");
    }
}

fn asks(line: &str, element: &Element) -> bool {
    matches!(decide(line, element), Decision::Confirm(_))
}

#[test]
fn a_page_takes_posted_keys_only_at_an_address_open_goes_to_unasked() {
    let rules: RiskRules = Config::default().risk_rules().unwrap();
    for address in [
        "https://example.com/a?b=1#c",
        "http://127.0.0.1:8765/a.html",
        "HTTPS://Example.com",
        // What follows the host is the page's own and is not judged.
        "https://example.com/s?q=a|b",
        "https://example.com/?f={x}&p=100%",
        "https://example.com/a^b#\"c\"",
    ] {
        assert!(rules.page_takes_keys(address), "{address}");
    }
    for address in [
        // The browser's developer tools and its own pages.
        "devtools://devtools/bundled/devtools_app.html?remoteBase=https://example.com/",
        "edge://settings/",
        "chrome://newtab/",
        "chrome-extension://abcdefgh/page.html",
        "view-source:https://example.com/",
        "file:///C:/Windows/",
        "about:blank",
        "javascript:alert(1)",
        "data:text/html,<p>",
        "blob:https://example.com/1",
        // No address at all: a document that gives none, or its name.
        "",
        "DevTools",
        // What `open` would start as an app unasked is no page's address.
        "notepad",
        "https:example.com",
        // A host is judged whole, and what `open` refuses in one is refused.
        "https://user:pw@example.com/",
        "https://",
        "javascript:location='https://example.com/'",
    ] {
        assert!(!rules.page_takes_keys(address), "{address}");
    }
    // The setting is the one of `open`: with no scheme allowed, no page.
    let none = RiskRules::new(&[], &[], &[]).unwrap();
    assert!(!none.page_takes_keys("https://example.com/"));
    // A file's address names no host, so no setting lets its page in.
    let file = RiskRules::new(&[], &[], &["file".to_owned()]).unwrap();
    assert!(!file.page_takes_keys("file:///C:/Windows/"));
}
