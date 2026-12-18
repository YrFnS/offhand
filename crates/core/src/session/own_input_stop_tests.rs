//! On the agent's own desktop the person's stop key ends a line between
//! any two things it posts: the parts of a long text, and the keys of a
//! `key` line, repeats too.

use super::fixtures::{batch, fake};
use super::own_input_tests::{key, observed, posted};
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use crate::actions::NamedKey;
use crate::desktop::Desktop;
use crate::modes::Mode;
use crate::platform::Posted;

/// Runs `focus #4`, then `line`, with the person's stop pending at the
/// look before the thing the line posts as number `at`, counted from 1 and
/// never the first. Gives what was posted.
///
/// Each of the two lines takes two looks, one before it and one when it
/// has passed its checks; then comes one before each thing after the first.
fn stopped_before(line: &str, at: usize) -> Vec<Posted> {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    quiet(&mut fake, 4 + (at - 2));
    fake.press(&moments([0, 100]));
    let lines = batch(&format!("focus #4\n{line}"));
    let ran = session.run(&mut fake, number, &lines).unwrap();
    is_stopped_at(&ran, 2);
    assert!(session.stopped(), "{line}: stopped before {at}");
    posted(&fake)
}

#[test]
fn the_stop_key_is_looked_at_before_every_part_of_a_long_text() {
    // Five parts: four of 100 characters and one of 50.
    let long: String = ('a'..='z').cycle().take(450).collect();
    let line = format!("type \"{long}\"");
    for at in 2..=5 {
        let parts = stopped_before(&line, at);
        assert_eq!(parts.len(), at - 1, "stopped before part {at}");
    }
}

#[test]
fn the_stop_key_is_looked_at_before_every_repeat_of_a_key() {
    let tab = key(4, NamedKey::Tab);
    for at in 2..=6 {
        let keys = stopped_before("key tab*6", at);
        assert_eq!(keys, vec![tab.clone(); at - 1], "stopped before {at}");
    }
    // And between two keys of one line, whichever repeats.
    let end = key(4, NamedKey::End);
    let wanted = [tab.clone(), tab.clone(), end.clone(), end];
    for at in 2..=5 {
        let keys = stopped_before("key tab*2 end*3", at);
        assert_eq!(keys, wanted[..at - 1], "stopped before {at}");
    }

    // With no stop, every repeat is posted.
    let mut fake = fake();
    let ran = super::own_input_tests::run(&mut fake, "focus #4\nkey tab*50");
    assert_eq!((ran, posted(&fake).len()), (None, 50));
}
