//! On the agent's own desktop a character goes only to a text field: a
//! window hands one that its target does not take to its other controls.

use super::fixtures::{batch, fake, fake_with, handle, tree_with};
use super::own_input_tests::{key, observed, posted, run, text, untouched};
use crate::actions::{Key, NamedKey};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, Posted};

/// Runs `focus #3`, then `line`, on a screen whose #3 is `role`, takes
/// focus and is named with a risk word ("Send"), with a person who would
/// say yes. Gives the refusal of `line`.
fn refused_at(role: Role, writable: bool, line: &str) -> (FakePlatform, String) {
    let mut fake = fake_with(tree_with("Send", |send| {
        send.role = role;
        send.capabilities.focus = true;
        send.capabilities.set_value = writable;
    }));
    fake.answer(Answer::Yes);
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let lines = batch(&format!("focus #3\n{line}"));
    let ran = session.run(&mut fake, number, &lines).unwrap();
    let stop = ran
        .stopped
        .unwrap_or_else(|| panic!("{line} ran at a {role:?}"));
    assert_eq!((ran.done, stop.line), (1, 2), "{role:?}: {line}");
    assert_eq!(stop.error.code, ErrorCode::Refused, "{role:?}: {line}");
    (fake, stop.error.message)
}

/// Every line that sends a character, and what its refusal calls it: typed
/// text, with a space or a line break or neither, and a key that is a
/// letter, a digit or punctuation, alone, repeated, or after a key with a
/// name.
const CHARACTERS: [(&str, &str); 8] = [
    ("type \"s\"", "`type`"),
    ("type \"a b\"", "`type`"),
    ("type \"\\n\"", "`type`"),
    ("key s", "the key `s`"),
    ("key 1", "the key `1`"),
    ("key .", "the key `.`"),
    ("key s*3", "the key `s`"),
    ("key tab s", "the key `s`"),
];

#[test]
fn a_character_is_refused_at_every_target_that_is_no_text_field() {
    // A combo box is a text entry too when `set` can write it: see below.
    let others = Role::ALL
        .into_iter()
        .filter(|role| !matches!(role, Role::TextField | Role::ComboBox));
    for role in others {
        // Whether it offers `set` or not: a role that is no field's decides.
        for writable in [false, true] {
            for (line, what) in CHARACTERS {
                let (fake, said) = refused_at(role, writable, line);
                let starts = format!("on the agent's own desktop {what} goes only to a text field");
                assert!(said.starts_with(&starts), "{role:?}: {line}: {said}");
                let names = format!("#3 is a {}:", role.word());
                assert!(said.contains(&names), "{role:?}: {said}");
                assert!(said.contains("`focus #N`"), "{said}");
                assert!(fake.asked().is_empty(), "{role:?}: {line}: asked");
                assert!(untouched(&fake), "{role:?}: {line}");
            }
        }
    }
}

#[test]
fn a_field_or_a_combo_box_that_cannot_be_written_takes_no_character_either() {
    for role in [Role::TextField, Role::ComboBox] {
        for (line, _) in CHARACTERS {
            let (fake, said) = refused_at(role, false, line);
            let names = format!("#3 is a {} that cannot be written", role.word());
            assert!(said.contains(&names), "{said}");
            assert!(fake.asked().is_empty() && untouched(&fake), "{line}");
        }
    }
}

#[test]
fn a_text_field_that_can_be_written_takes_every_character() {
    let mut fake = fake();
    let lines = "focus #4\ntype \"s\"\nkey s 1 . tab";
    assert_eq!(run(&mut fake, lines), None);
    let character = |key| Posted::Key {
        to: handle(4),
        key: Key::Char(key),
    };
    let wanted = [
        text(4, "s"),
        character('s'),
        character('1'),
        character('.'),
        key(4, NamedKey::Tab),
    ];
    assert_eq!(posted(&fake), wanted);
    assert!(fake.asked().is_empty());
}

#[test]
fn a_line_break_written_as_two_characters_is_posted_as_one() {
    let mut fake = fake();
    let lines = "focus #4\ntype \"a\\r\\nb\\rc\\n\"";
    assert_eq!(run(&mut fake, lines), None);
    // A carriage return alone stays one: the platform presses Enter for it.
    // Each line break ends a part: the keyboard may have moved with it.
    let wanted = [text(4, "a\n"), text(4, "b\r"), text(4, "c\n")];
    assert_eq!(posted(&fake), wanted);
}

#[test]
fn a_key_with_a_name_goes_to_a_target_that_is_no_text_field() {
    // "Save draft", #2, matches no risk word, so Enter and Space ask nobody.
    let names = "enter space tab escape backspace delete insert home end pageup pagedown up down \
                 left right f1 f12";
    let button = tree_with("Save draft", |save| save.capabilities.focus = true);
    let mut fake = fake_with(button);
    assert_eq!(run(&mut fake, &format!("focus #2\nkey {names}")), None);
    assert_eq!(posted(&fake).len(), names.split_whitespace().count());
    assert!(fake.asked().is_empty());
}

#[test]
fn on_the_persons_desktop_a_character_still_goes_to_what_holds_the_keyboard() {
    // Drive mode there is as it was: the focused element is a button.
    let button = tree_with("To", |to| to.role = Role::Button);
    let mut fake = fake_with(button);
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
    let ran = session.run(&mut fake, number, &batch("type \"s\"\nkey s"));
    assert_eq!(ran.unwrap().stopped, None);
    assert!(!fake.received().is_empty() && fake.posted().is_empty());
}
