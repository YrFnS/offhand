//! Posted input on the agent's own desktop for an element that a web page
//! draws, which has no window of its own: the platform asks it to take the
//! keyboard of its page before every post, and every rule of posted input
//! comes before that ask as it comes before a post.

use super::fixtures::{MODES, batch, fake_with, handle, stop_code, tree, tree_with};
use super::own_input_tests::{key, observed, posted, run, text, untouched};
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use crate::actions::{Key, NamedKey};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, ElementHandle, Posted, RawElement};

/// `tree` as a web page draws it: "Send" (#3), "To" (#4) and "Password"
/// (#8) have no window of their own, and each takes the keyboard of the
/// page when it is asked to, or none does (`holds`).
fn page(tree: RawElement, holds: bool) -> FakePlatform {
    let mut fake = fake_with(tree);
    for id in [3, 4, 8] {
        fake.draw_in_a_page(handle(id), holds);
    }
    fake
}

/// The fixture screen with "Send", #3, named with a risk word, as a control
/// that takes focus and has no press action.
fn send_takes_keys() -> RawElement {
    tree_with("Send", |send| {
        send.capabilities.focus = true;
        send.capabilities.press = false;
    })
}

/// The element `id`, asked for the keyboard of its page `times` times.
fn asked(id: u64, times: usize) -> Vec<ElementHandle> {
    vec![handle(id); times]
}

/// Runs `lines` on `fake` in a new session on the agent's own desktop,
/// after `script` changed what the platform answers from then on. Gives how
/// many lines ran and the error that stopped the batch.
fn run_when(
    fake: &mut FakePlatform,
    script: impl FnOnce(&mut FakePlatform),
    lines: &str,
) -> (usize, Option<Error>) {
    let (mut session, number) = observed(Mode::Background, Desktop::Own, fake);
    script(fake);
    let ran = session.run(fake, number, &batch(lines)).unwrap();
    (ran.done, ran.stopped.map(|stop| stop.error))
}

#[test]
fn text_and_keys_reach_a_field_of_a_page_asked_for_the_keyboard_before_every_post() {
    let long: String = ('a'..='z').cycle().take(250).collect();
    let mut fake = page(tree(), true);
    let lines = format!("focus #4\ntype \"{long}\"\nkey tab*2 enter");
    assert_eq!(run(&mut fake, &lines), None);
    let tab = key(4, NamedKey::Tab);
    let wanted = [
        text(4, &long[..100]),
        text(4, &long[100..200]),
        text(4, &long[200..]),
        tab.clone(),
        tab,
        key(4, NamedKey::Enter),
    ];
    assert_eq!(posted(&fake), wanted);
    // Once for each part of the text and for each key, repeats too.
    assert_eq!(fake.asked_to_hold(), asked(4, 6));
    // The `focus` line asked nothing of the platform, as for any element.
    assert!(fake.received().is_empty(), "{:?}", fake.received());
}

#[test]
fn an_element_that_does_not_take_the_keyboard_of_its_page_is_refused_with_nothing_posted() {
    for line in ["type \"x\"", "key enter", "key tab*3"] {
        let mut fake = page(tree(), false);
        let lines = format!("focus #4\n{line}");
        let (done, error) = run_when(&mut fake, |_| {}, &lines);
        let error = error.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!((done, error.code), (1, ErrorCode::Refused), "{line}");
        assert!(error.message.contains("keyboard of its page"), "{error}");
        // It was asked once, and the line ended there.
        assert_eq!(fake.asked_to_hold(), asked(4, 1), "{line}");
        assert!(untouched(&fake), "{line}");
    }
}

#[test]
fn the_gate_judges_an_element_of_a_page_before_it_is_asked_for_the_keyboard() {
    for (tree, lines, id, wanted) in [
        // A password field, then Enter on a button named with a risk word.
        (tree(), "focus #8\ntype \"secret\"", 8, text(8, "secret")),
        (
            send_takes_keys(),
            "focus #3\nkey enter",
            3,
            key(3, NamedKey::Enter),
        ),
    ] {
        let mut fake = page(tree.clone(), true);
        let stopped = run(&mut fake, lines);
        assert_eq!(stopped, Some(ErrorCode::NeedsConfirm), "{lines}");
        let (question, _) = &fake.asked()[0];
        assert!(!question.contains("secret"), "{question}");
        assert_eq!(fake.asked().len(), 1, "{lines}");
        assert!(fake.asked_to_hold().is_empty(), "{lines}: asked unjudged");
        assert!(untouched(&fake), "{lines}: posted before the answer");

        let mut fake = page(tree, true);
        fake.answer(Answer::Yes);
        assert_eq!(run(&mut fake, lines), None, "{lines}");
        assert_eq!(fake.asked().len(), 1, "{lines}");
        assert_eq!(fake.asked_to_hold(), asked(id, 1), "{lines}");
        assert_eq!(posted(&fake), [wanted], "{lines}");
    }
}

#[test]
fn a_character_goes_only_to_a_text_field_of_a_page_that_set_can_write() {
    let read_only = tree_with("To", |to| to.capabilities.set_value = false);
    for (tree, lines) in [
        (send_takes_keys(), "focus #3\ntype \"s\""),
        (send_takes_keys(), "focus #3\nkey s"),
        (read_only.clone(), "focus #4\ntype \"s\""),
        (read_only, "focus #4\nkey tab s"),
    ] {
        let mut fake = page(tree, true);
        fake.answer(Answer::Yes);
        assert_eq!(run(&mut fake, lines), Some(ErrorCode::Refused), "{lines}");
        assert!(fake.asked().is_empty(), "{lines}: the person was asked");
        assert!(fake.asked_to_hold().is_empty(), "{lines}");
        assert!(untouched(&fake), "{lines}");
    }
}

#[test]
fn a_combo_box_of_a_page_takes_characters_only_when_set_can_write_it() {
    // The search box of a page is often one: it has a value to write.
    let writable = tree_with("To", |to| to.role = Role::ComboBox);
    let mut fake = page(writable, true);
    assert_eq!(run(&mut fake, "focus #4\ntype \"ab\"\nkey c"), None);
    let letter = Posted::Key {
        to: handle(4),
        key: Key::Char('c'),
    };
    assert_eq!(posted(&fake), [text(4, "ab"), letter]);
    assert_eq!(fake.asked_to_hold(), asked(4, 2));
    // One that only opens a list has none, and a letter would choose from it.
    let closed = tree_with("To", |to| {
        to.role = Role::ComboBox;
        to.capabilities.set_value = false;
    });
    for lines in ["focus #4\ntype \"s\"", "focus #4\nkey s"] {
        let mut fake = page(closed.clone(), true);
        fake.answer(Answer::Yes);
        assert_eq!(run(&mut fake, lines), Some(ErrorCode::Refused), "{lines}");
        assert!(fake.asked_to_hold().is_empty(), "{lines}");
        assert!(untouched(&fake), "{lines}");
    }
}

#[test]
fn a_page_is_asked_and_posted_to_only_while_the_person_is_shown_the_desktop() {
    let long: String = ('a'..='z').cycle().take(250).collect();
    let typed = format!("focus #4\ntype \"{long}\"");
    // Not shown from the start: before the gate, so nobody is asked.
    for lines in [typed.as_str(), "focus #8\ntype \"x\"", "focus #4\nkey tab"] {
        let mut fake = page(tree(), true);
        fake.answer(Answer::Yes);
        let (done, error) = run_when(&mut fake, |fake| fake.set_shown(false), lines);
        let error = error.unwrap_or_else(|| panic!("{lines} ran with nobody shown it"));
        assert_eq!((done, error.code), (1, ErrorCode::Refused), "{lines}");
        assert!(error.message.contains("watch window"), "{error}");
        assert!(fake.asked().is_empty(), "{lines}: the person was asked");
        assert!(fake.asked_to_hold().is_empty(), "{lines}");
        assert!(untouched(&fake), "{lines}");
    }
    // Lost part way: one look before the gate, then one before each post.
    for (lines, answers, sent) in [
        (typed.as_str(), 2, 1),
        (typed.as_str(), 3, 2),
        ("focus #4\nkey tab*4", 3, 2),
    ] {
        let mut fake = page(tree(), true);
        let lose = |fake: &mut FakePlatform| fake.lose_shown_after(answers);
        let (_, error) = run_when(&mut fake, lose, lines);
        let error = error.unwrap_or_else(|| panic!("{lines} ran to its end"));
        assert!(error.message.contains("watch window"), "{error}");
        // No ask after the look that said no.
        assert_eq!(fake.posted().len(), sent, "{lines}");
        assert_eq!(fake.asked_to_hold(), asked(4, sent), "{lines}");
    }
}

#[test]
fn the_stop_key_ends_a_line_before_the_next_ask_of_a_page() {
    let long: String = ('a'..='z').cycle().take(450).collect();
    let typed = format!("type \"{long}\"");
    // The stop is pending at the look before the thing posted as number
    // `at`: two looks for each of the two lines, then one before each
    // thing after the first (see `own_input_stop_tests`).
    for (line, at) in [(typed.as_str(), 2), (typed.as_str(), 4), ("key tab*6", 3)] {
        let mut fake = page(tree(), true);
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        quiet(&mut fake, 4 + (at - 2));
        fake.press(&moments([0, 100]));
        let lines = batch(&format!("focus #4\n{line}"));
        let ran = session.run(&mut fake, number, &lines).unwrap();
        is_stopped_at(&ran, 2);
        assert!(session.stopped(), "{line}: stopped before {at}");
        assert_eq!(fake.posted().len(), at - 1, "{line}");
        assert_eq!(fake.asked_to_hold(), asked(4, at - 1), "{line}");
    }
}

#[test]
fn a_key_with_a_modifier_stays_needs_drive_for_an_element_of_a_page() {
    for line in ["key ctrl+a", "key shift+a", "key tab ctrl+enter"] {
        let mut fake = page(tree(), true);
        fake.answer(Answer::Yes);
        let lines = format!("focus #4\n{line}");
        assert_eq!(
            run(&mut fake, &lines),
            Some(ErrorCode::NeedsDrive),
            "{line}"
        );
        assert!(fake.asked().is_empty(), "{line}: the person was asked");
        assert!(fake.asked_to_hold().is_empty(), "{line}");
        assert!(untouched(&fake), "{line}");
    }
}

#[test]
fn on_the_persons_desktop_no_element_of_a_page_is_asked_for_its_keyboard() {
    for mode in MODES {
        for line in ["focus #4", "type \"hi\"", "key tab", "key enter"] {
            let mut fake = page(tree(), true);
            let (mut session, number) = observed(mode, Desktop::Person, &mut fake);
            session.run(&mut fake, number, &batch(line)).unwrap();
            assert!(fake.asked_to_hold().is_empty(), "{mode:?}: {line}");
            assert!(fake.posted().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn where_nothing_shows_where_a_key_goes_an_element_its_parent_draws_stays_unsupported() {
    // Scripted both ways, the one nothing was shown for decides.
    for line in ["type \"x\"", "key enter"] {
        let mut fake = page(tree(), true);
        fake.draw_by_parent(handle(4));
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let lines = batch(&format!("focus #4\n{line}"));
        let ran = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(stop_code(&ran), Some(ErrorCode::Unsupported), "{line}");
        assert!(fake.asked_to_hold().is_empty(), "{line}");
        assert!(untouched(&fake), "{line}");
    }
}
