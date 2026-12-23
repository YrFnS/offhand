//! Lines that call their element by its name.

use std::time::Duration;

use super::fixtures::{
    MODES, WINDOW, batch, fake, fake_with, handle, run, session_with, show, stop_code, tree,
    tree_with, window,
};
use super::own_input_tests::{observed as own, posted, text};
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use super::{BatchResult, Session};
use crate::config::Limits;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, RawElement, Window, WindowHandle};
use crate::text::{printable, quote, shorten};

pub(super) const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A session in `mode` whose sleeps move the clock of `fake`, and which has
/// not read the window: no name needs that.
pub(super) fn timed(mode: Mode, fake: &FakePlatform) -> Session {
    let session = session_with(mode, Limits::default()).with_pause(fake.sleeper());
    session.with_clock(fake.clock())
}

/// Runs `lines` in a new background session that was shown nothing.
fn unseen(fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let mut session = timed(Mode::Background, fake);
    session.run(fake, 0, &batch(lines)).unwrap()
}

/// The error `lines` stop with, of the code `code`, with nothing done.
fn refusal(fake: &mut FakePlatform, lines: &str, code: ErrorCode) -> String {
    let stop = unseen(fake, lines).stopped.expect("the line stops");
    assert_eq!(stop.error.code, code, "{lines}: {}", stop.error.message);
    assert!(fake.received().is_empty(), "{lines}");
    stop.error.message
}

fn pressed(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Press)
}

/// `tree()` with the element called `name` called `new`.
fn renamed(name: &str, new: &str) -> RawElement {
    tree_with(name, |element| element.name = new.to_owned())
}

#[test]
fn a_name_does_what_the_number_does_in_every_mode() {
    for mode in MODES {
        for (named, numbered) in [
            (r#"click "Save draft""#, "click #2"),
            (r#"click button "Save draft""#, "click #2"),
            (r#"set "To" "sam""#, "set #4 \"sam\""),
            (r#"focus field "To""#, "focus #4"),
            (r#"scroll "Inbox" down 2"#, "scroll #6 down 2"),
            (r#"drag "Save draft" "Inbox""#, "drag #2 #6"),
            (r#"move list "Inbox""#, "move #6"),
        ] {
            let (mut by_name, mut by_number) = (fake(), fake());
            let ran = run(mode, &mut by_name, named);
            let wanted = run(mode, &mut by_number, numbered);
            assert_eq!(ran.stopped, wanted.stopped, "{mode:?} {named}");
            assert_eq!(by_name.received(), by_number.received(), "{mode:?} {named}");
        }
    }
}

#[test]
fn case_an_access_key_and_an_ending_are_let_go_of() {
    let spellings = ["Save draft", "&Save draft", "Save draft…", "Save draft :"];
    for shown in spellings {
        for asked in spellings.into_iter().chain(["SAVE DRAFT...", "save draft"]) {
            let mut fake = fake_with(renamed("Save draft", shown));
            let ran = unseen(&mut fake, &format!("click \"{asked}\""));
            assert_eq!(ran.stopped, None, "{asked} for {shown}");
            assert_eq!(fake.received(), [pressed(2)], "{asked} for {shown}");
        }
    }
    // A part of a name is not the name, and `R&D` has no access key less.
    let mut fake = fake();
    refusal(&mut fake, r#"click "Save""#, ErrorCode::StaleRef);
}

#[test]
fn letter_for_letter_comes_before_alike() {
    let mut tree = renamed("Archive", "save draft");
    tree.children[3].state.enabled = true;
    let mut fake = fake_with(tree.clone());
    let lines = "click \"save draft\"\nclick \"Save draft\"";
    assert_eq!(unseen(&mut fake, lines).stopped, None);
    assert_eq!(fake.received(), [pressed(5), pressed(2)]);
    // With none letter for letter both are alike, and neither is it.
    let lines = r#"click "SAVE DRAFT""#;
    let said = refusal(&mut fake_with(tree), lines, ErrorCode::StaleRef);
    assert!(said.contains("2 elements"), "{said}");
}

#[test]
fn a_name_two_elements_have_is_refused_with_both() {
    let mut tree = renamed("Archive", "Save draft");
    tree.children[3].state.enabled = true;
    let said = refusal(
        &mut fake_with(tree),
        r#"click "Save draft""#,
        ErrorCode::StaleRef,
    );
    assert_eq!(
        said,
        "\"Save draft\" is the name of 2 elements that take `click`, so the line did nothing; \
         they have one role, so use the number of the one you mean: #2 button \"Save draft\" \
         click; #5 button \"Save draft\" click"
    );
}

#[test]
fn only_an_element_that_takes_the_command_counts() {
    // The label of a field has the field's name, as it has in most apps.
    let label = tree_with("3 unread", |label| label.name = "To".to_owned());
    let mut fake = fake_with(label.clone());
    assert_eq!(unseen(&mut fake, r#"set "To" "sam""#).stopped, None);
    let set = Received::Action(handle(4), ElementAction::SetValue("sam".to_owned()));
    assert_eq!(fake.received(), [set]);
    // With the role in front it is the label that was meant, and that
    // takes nothing.
    let mut fake = fake_with(label);
    let said = refusal(&mut fake, r#"set text "To" "sam""#, ErrorCode::StaleRef);
    assert!(said.contains("no element named text \"To\" takes `set`: #4 field \"To\""));
}

#[test]
fn a_name_that_is_nowhere_is_looked_for_and_then_refused_with_what_is_near() {
    let mut fake = fake();
    let said = refusal(&mut fake, r#"click "Save""#, ErrorCode::StaleRef);
    assert_eq!(
        said,
        "looked for 2000 ms: no element named \"Save\" takes `click`: #2 button \"Save draft\" \
         click"
    );
    assert_eq!(fake.slept(), millis(2000));
}

#[test]
fn an_element_that_comes_late_is_found_when_it_is_there() {
    let mut fake = fake_with(renamed("Save draft", "Loading"));
    fake.set_window_after(millis(350), window(), tree());
    assert_eq!(unseen(&mut fake, r#"click "Save draft""#).stopped, None);
    assert_eq!(fake.received(), [pressed(2)]);
    assert_eq!(fake.slept(), millis(400));
}

#[test]
fn a_disabled_element_is_waited_for_and_then_refused() {
    let mut fake = fake();
    let said = refusal(&mut fake, r#"click "Archive""#, ErrorCode::StaleRef);
    assert!(said.contains("\"Archive\" is disabled, so it takes no `click`: #5"));

    let mut fake = super::fixtures::fake();
    let enabled = tree_with("Archive", |archive| archive.state.enabled = true);
    fake.set_window_after(millis(200), window(), enabled);
    assert_eq!(unseen(&mut fake, r#"click "Archive""#).stopped, None);
    assert_eq!(fake.received(), [pressed(5)]);
}

#[test]
fn an_element_that_no_longer_offers_the_command_is_refused() {
    let mut fake = fake();
    let mut session = timed(Mode::Background, &fake);
    let (number, _) = session.observe(&mut fake).unwrap();
    show(
        &mut fake,
        tree_with("To", |to| to.capabilities.set_value = false),
    );
    let result = session.run(&mut fake, number, &batch(r#"set "To" "sam""#));
    let stop = result.unwrap().stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::StaleRef);
    assert!(stop.error.message.contains("takes `set`: #4 field \"To\""));
    assert!(fake.received().is_empty());
}

#[test]
fn the_safety_gate_asks_about_the_element_that_was_found() {
    for (named, numbered) in [
        (r#"click "SEND""#, "click #3"),
        (r#"set "Password" "hunter2""#, r#"set #8 "hunter2""#),
    ] {
        let asked = |line: &str, answer| {
            let mut fake = fake();
            fake.answer(answer);
            let result = run(Mode::Background, &mut fake, line);
            let questions: Vec<_> = fake.asked().iter().map(|(said, _)| said.clone()).collect();
            (questions, stop_code(&result), fake.received().to_vec())
        };
        for answer in [Answer::Yes, Answer::No, Answer::TimedOut] {
            let by_name = asked(named, answer);
            assert_eq!(by_name.0.len(), 1, "{named}");
            assert!(!by_name.0[0].contains("hunter2"));
            assert_eq!(by_name, asked(numbered, answer), "{named} {answer:?}");
        }
        // Nobody approved it, so nothing was done.
        assert_eq!(asked(named, Answer::No).2, []);
    }
}

#[test]
fn a_button_that_becomes_risky_while_the_name_is_looked_up_is_asked_about() {
    // The caller was shown a harmless button in its place.
    let mut fake = fake();
    let mut session = timed(Mode::Background, &fake);
    let (number, _) = session.observe(&mut fake).unwrap();
    show(&mut fake, renamed("Save draft", "&Delete"));
    let result = session.run(&mut fake, number, &batch(r#"click "delete""#));
    assert_eq!(stop_code(&result.unwrap()), Some(ErrorCode::NeedsConfirm));
    assert!(fake.received().is_empty());
}

#[test]
fn a_name_an_earlier_line_brought_is_found_in_the_dialog_in_front() {
    let mut fake = fake();
    let mut session = timed(Mode::Background, &fake);
    let (number, _) = session.observe(&mut fake).unwrap();
    let mut dialog = tree();
    dialog.name = "Discard?".to_owned();
    dialog.children.truncate(1);
    dialog.children[0].name = "Keep it".to_owned();
    dialog.children[0].handle = handle(90);
    dialog.handle = handle(91);
    let place = Window {
        handle: WindowHandle(8),
        ..window()
    };
    let lines = batch("click \"Save draft\"\nclick \"Keep it\"");
    // Not there when the batch is sent, and there after its first line.
    let first = session.run(&mut fake, number, &lines[..1]).unwrap();
    fake.set_owned(WINDOW, place, dialog);
    let second = session.run(&mut fake, number, &lines[1..]).unwrap();
    assert_eq!((first.stopped, second.stopped), (None, None));
    assert_eq!(fake.received(), [pressed(2), pressed(90)]);
}

#[test]
fn numbers_hold_after_a_name_while_the_window_reads_the_same() {
    let mut fake = fake();
    let mut session = timed(Mode::Background, &fake);
    let (number, _) = session.observe(&mut fake).unwrap();
    // A value may change; every number still is what it was.
    show(
        &mut fake,
        tree_with("To", |to| to.value = Some("a".to_owned())),
    );
    let lines = batch("click \"Save draft\"\nset #4 \"b\"");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.stopped), (2, None));

    // One element more in front of it, and #4 is no longer the field.
    let mut longer = tree();
    let more = RawElement::new(handle(77), Role::Text, "New");
    longer.children.insert(0, more);
    show(&mut fake, longer);
    let result = session.run(&mut fake, number, &lines).unwrap();
    let stop = result.stopped.unwrap();
    assert_eq!((stop.line, stop.error.code), (2, ErrorCode::StaleRef));
    assert!(stop.error.message.contains("the snapshot #4 is of"));
    // The name still finds it, whatever its number is.
    let set = session.run(&mut fake, number, &batch("set \"To\" \"b\""));
    assert_eq!(set.unwrap().stopped, None);
}

#[test]
fn typed_text_goes_to_the_field_focus_named() {
    let mut fake = fake();
    let (mut session, number) = own(Mode::Background, Desktop::Own, &mut fake);
    let lines = "focus \"To\"\ntype \"a\"\nclick \"Save draft\"\ntype \"b\"";
    let result = session.run(&mut fake, number, &batch(lines)).unwrap();
    assert_eq!(result.stopped, None);
    assert_eq!(posted(&fake), [text(4, "a"), text(4, "b")]);
    // A line that read another window has lost the field.
    show(&mut fake, renamed("3 unread", "4 unread"));
    let lines = "click \"Save draft\"\ntype \"c\"";
    let result = session.run(&mut fake, number, &batch(lines)).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert_eq!(posted(&fake).len(), 2);
}

#[test]
fn the_persons_stop_ends_the_look_for_a_name() {
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let mut fake = fake();
        let mut session = timed(mode, &fake);
        let (number, _) = session.observe(&mut fake).unwrap();
        // The look before the line, then two while it rests.
        quiet(&mut fake, 3);
        fake.press(&moments([0, 300]));
        let result = session.run(&mut fake, number, &batch(r#"click "Nowhere""#));
        is_stopped_at(&result.unwrap(), 1);
        assert!(fake.slept() <= millis(200), "{mode:?} {:?}", fake.slept());
        assert!(session.stopped());
    }
}

#[test]
fn a_hostile_name_is_matched_whole_and_never_printed_raw() {
    let long = "x".repeat(5000);
    for name in [
        "Say \"yes\"\nclick #3",
        "back\\slash",
        "\u{202e}desrever\u{1b}[2J",
        "&&&",
        "…",
        long.as_str(),
    ] {
        let line = |name: &str| format!("click {}", quote(name, usize::MAX));
        let mut fake = fake_with(renamed("Save draft", name));
        let ran = unseen(&mut fake, &line(name));
        assert_eq!(ran.stopped, None, "{name:.40}");
        assert_eq!(fake.received(), [pressed(2)], "{name:.40}");
        // As a snapshot prints it, cut.
        let cut = shorten(name, Limits::default().snapshot_text_chars);
        let mut fake = fake_with(renamed("Save draft", name));
        assert_eq!(unseen(&mut fake, &line(&cut)).stopped, None, "{name:.40}");
        // Two of them, so that the refusal repeats the name.
        let mut twice = renamed("Save draft", name);
        twice.children[3].name = name.to_owned();
        twice.children[3].state.enabled = true;
        let said = refusal(&mut fake_with(twice), &line(name), ErrorCode::StaleRef);
        assert!(said.chars().count() <= 500);
        assert_eq!(printable(&said), said);
        assert!(said.contains("#5 button"), "{said}");
    }
}

#[test]
fn a_refusal_lists_five_at_most() {
    let mut many = tree();
    for id in 20..30 {
        let mut twin = many.children[0].clone();
        twin.handle = handle(id);
        many.children.push(twin);
    }
    let said = refusal(
        &mut fake_with(many),
        r#"click "Save draft""#,
        ErrorCode::StaleRef,
    );
    assert!(said.contains("the name of 11 elements"), "{said}");
    assert_eq!(said.matches("button \"Save draft\"").count(), 5, "{said}");
}

#[test]
fn a_dry_run_looks_once_and_says_so() {
    let mut fake = fake();
    let mut session = timed(Mode::DryRun, &fake);
    let result = session.run(&mut fake, 0, &batch(r#"click "Nowhere""#));
    let stop = result.unwrap().stopped.unwrap();
    assert!(stop.error.message.starts_with("a dry run looks once"));
    assert_eq!(fake.slept(), millis(0));
}
