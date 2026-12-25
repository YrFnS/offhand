//! Keys and clicks with a modifier held on the agent's own desktop: what is
//! posted, where it goes, and that the gate judges each as in drive mode.

use super::fixtures::{fake, fake_with, handle, tree_with};
use super::own_input_tests::{posted, run};
use crate::actions::{Button, Key, Modifiers, NamedKey};
use crate::error::ErrorCode;
use crate::platform::{Answer, Posted};

fn held(modifiers: &str) -> Modifiers {
    Modifiers::parse(modifiers).expect("they are modifiers")
}

fn key(to: u64, modifiers: &str, key: Key) -> Posted {
    let to = handle(to);
    Posted::Key { to, key }.held(held(modifiers))
}

fn click(at: (i32, i32), button: Button, double: bool, modifiers: &str) -> Posted {
    let plain = Posted::Click {
        x: at.0,
        y: at.1,
        button,
        double,
    };
    plain.held(held(modifiers))
}

#[test]
fn a_combination_is_posted_whole_and_a_plain_key_beside_it_holds_nothing() {
    let mut fake = fake();
    let lines = "focus #4\nkey ctrl+s\nkey tab ctrl+shift+end*2";
    assert_eq!(run(&mut fake, lines), None);
    let end = || key(4, "ctrl+shift", Key::Named(NamedKey::End));
    let to = handle(4);
    let tab = Posted::Key {
        to,
        key: Key::Named(NamedKey::Tab),
    };
    let expected = [key(4, "ctrl", Key::Char('s')), tab, end(), end()];
    assert_eq!(posted(&fake), expected);
    assert!(fake.asked().is_empty() && fake.received().is_empty());
}

/// Ctrl and a letter is a shortcut of the window. A letter with Shift is a
/// character, and goes where characters go.
#[test]
fn a_shortcut_goes_to_any_control_and_a_capital_letter_to_a_field_alone() {
    let button = tree_with("Save draft", |save| save.capabilities.focus = true);
    for (line, code) in [
        ("focus #2\nkey ctrl+s", None),
        ("focus #2\nkey shift+s", Some(ErrorCode::Refused)),
        ("focus #4\nkey shift+s", None),
    ] {
        let mut fake = fake_with(button.clone());
        assert_eq!(run(&mut fake, line), code, "{line}");
        assert_eq!(posted(&fake).len(), usize::from(code.is_none()), "{line}");
    }
}

#[test]
fn a_click_with_a_modifier_is_posted_even_where_a_plain_one_is_a_press() {
    for (line, expected) in [
        (
            "click #2 ctrl",
            vec![click((140, 210), Button::Left, false, "ctrl")],
        ),
        (
            "click 540,210 right ctrl+shift",
            vec![click((140, 210), Button::Right, false, "ctrl+shift")],
        ),
        (
            "click #2 double shift",
            vec![
                click((140, 210), Button::Left, false, "shift"),
                click((140, 210), Button::Left, true, "shift"),
            ],
        ),
    ] {
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), None, "{line}");
        assert_eq!(posted(&fake), expected, "{line}");
        assert!(fake.received().is_empty(), "{line}: nothing was pressed");
    }
}

#[test]
fn what_a_modified_click_lands_on_is_judged_as_for_a_plain_one() {
    for line in ["click #3 ctrl", "click 640,210 shift"] {
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), Some(ErrorCode::NeedsConfirm));
        assert!(posted(&fake).is_empty(), "{line}");
        fake.answer(Answer::Yes);
        assert_eq!(run(&mut fake, line), None, "{line}");
        assert_eq!(posted(&fake).len(), 1, "{line}");
    }
}
