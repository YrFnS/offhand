//! On the agent's own desktop, a key that makes a character into a password
//! field waits for the person's yes.

use super::fixtures::{fake_with, handle};
use super::own_input_tests::{asks, run};
use crate::actions::Key;
use crate::platform::Posted;

#[test]
fn a_key_that_makes_a_character_into_a_password_field_asks() {
    let tree = super::fixtures::tree();
    let char_key = |key| Posted::Key {
        to: handle(8),
        key: Key::Char(key),
    };
    asks(&tree, "focus #8\nkey a", &[char_key('a')]);
    asks(
        &tree,
        "focus #8\nkey 1*3",
        &[char_key('1'), char_key('1'), char_key('1')],
    );
    // A named key is posted unasked.
    let mut fake = fake_with(tree);
    assert_eq!(run(&mut fake, "focus #8\nkey tab"), None);
    assert!(fake.asked().is_empty());
}
