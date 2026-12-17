use super::key::{Key, KeyCombo, KeyPress, Modifiers, NamedKey};

#[test]
fn parses_plain_and_named_keys() {
    assert_eq!(KeyCombo::parse("t").unwrap().key, Key::Char('t'));
    assert_eq!(KeyCombo::parse("T").unwrap().key, Key::Char('t'));
    assert_eq!(
        KeyCombo::parse("Return").unwrap().key,
        Key::Named(NamedKey::Enter)
    );
    assert_eq!(
        KeyCombo::parse("f12").unwrap().key,
        Key::Named(NamedKey::F(12))
    );
}

#[test]
fn modifier_aliases_meet_in_one_form() {
    let combo = KeyCombo::parse("Control+Option+cmd+SHIFT+t").unwrap();
    assert_eq!(
        combo.modifiers,
        Modifiers {
            ctrl: true,
            shift: true,
            alt: true,
            meta: true
        }
    );
    assert_eq!(combo.to_string(), "ctrl+shift+alt+meta+t");
}

#[test]
fn plus_and_star_are_keys_too() {
    assert_eq!(KeyCombo::parse("+").unwrap().key, Key::Char('+'));
    assert_eq!(KeyCombo::parse("ctrl++").unwrap().to_string(), "ctrl++");
    assert_eq!(KeyPress::parse("*").unwrap().combo.key, Key::Char('*'));
    assert_eq!(KeyPress::parse("ctrl+*").unwrap().to_string(), "ctrl+*");
}

#[test]
fn repeat_count_round_trips() {
    let press = KeyPress::parse("tab*3").unwrap();
    assert_eq!(press.repeat, 3);
    assert_eq!(press.to_string(), "tab*3");
    assert_eq!(KeyPress::parse("tab").unwrap().to_string(), "tab");
}

#[test]
fn rejects_what_is_not_a_key() {
    for bad in [
        "ctrl", "ctrl+", "hyper+t", "f25", "f0", "tab*0", "tab*x", "ab",
    ] {
        assert!(KeyPress::parse(bad).is_err(), "`{bad}` should not parse");
    }
}
