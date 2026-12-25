//! `done` of a window in which a few texts never hold still, and what it
//! still catches.

use std::time::Duration;

use super::fixtures::{Ran, Told, fake, run_in, tree, unbound, window};
use super::step::{Check, End, Took};
use crate::config::{Limits, Run};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::FakePlatform;
use crate::platform::{ElementHandle, RawElement};

/// The time a model of these tests takes for a reply, in which the window
/// changes once.
const THINKS: Duration = Duration::from_millis(1000);

/// The fixture window with one text more for each of `texts`, #5 the
/// first.
fn with_texts(to: &str, texts: &[&str]) -> RawElement {
    let mut root = tree(to);
    for (at, text) in (50..).step_by(10).zip(texts) {
        let mut shown = RawElement::new(ElementHandle(at), Role::Text, *text);
        shown.bounds = root.bounds;
        root.children.push(shown);
    }
    root
}

/// A desktop whose window reads as each of `trees` in turn, one a reply.
fn turning(trees: Vec<RawElement>) -> FakePlatform {
    let mut fake = fake();
    for (at, tree) in (0_u32..).zip(trees) {
        // Half a reply early, so that no look falls on the change.
        let after = (THINKS * at).saturating_sub(THINKS / 2);
        fake.set_window_after(after, window(), tree);
    }
    fake
}

/// A clock that ticks with every reply, for `ticks` replies.
fn clock(ticks: u32) -> FakePlatform {
    let tree = |tick| with_texts("sam", &[&format!("10:00:{tick:02}")]);
    turning((0..ticks).map(tree).collect())
}

/// Runs the task on `fake` with `replies` and `changing_texts` at `most`.
fn run(fake: &mut FakePlatform, replies: &[&str], most: usize) -> (Ran, Told) {
    let mut model = Told::new(replies).thinking(fake.sleeper(), THINKS);
    let limits = Limits::default();
    let mut session = unbound(Mode::Background, limits.clone(), fake);
    let bounds = Run {
        changing_texts: most,
        ..Run::default()
    };
    let ran = run_in(&mut session, fake, &mut model, &bounds, &limits);
    (ran, model)
}

/// What the look after each `done` found, and None for another reply.
fn checks(ran: &Ran) -> Vec<Option<Check>> {
    let check = |took: &Took| match took {
        Took::Done { check, .. } => Some(*check),
        Took::Nothing(_) | Took::Lines { .. } | Took::Fail(_) => None,
    };
    ran.steps.iter().map(|step| check(&step.took)).collect()
}

const CHANGED: Option<Check> = Some(Check::Changed);
const TICKING: Option<Check> = Some(Check::Ticking);

#[test]
fn a_task_on_a_window_with_a_running_clock_ends_as_done() {
    let (ran, model) = run(&mut clock(40), &["done \"saved\""; 40], 3);
    assert_eq!(ran.end, End::Done("saved".to_owned()));
    // The first is not taken: the model is told what it had not seen.
    assert_eq!(checks(&ran), [CHANGED, TICKING]);
    let told = &model.shown[1].0;
    assert!(
        told.starts_with("you said the task is done (saved), and since then the text of #5"),
        "{told}"
    );
    assert!(model.shown[1].1.contains("#5 text \"10:00:01\""));
}

#[test]
fn with_the_setting_at_zero_only_a_window_that_holds_still_is_done() {
    let (ran, _) = run(&mut clock(40), &["done \"saved\""; 40], 0);
    assert_eq!(ran.end, End::Steps);
    assert!(checks(&ran).iter().all(|check| *check == CHANGED));
}

#[test]
fn a_text_that_had_not_changed_before_is_told_to_the_model_first() {
    // The clock ticks each time; the status changes at the third look.
    let tree = |tick, status| with_texts("sam", &[&format!("10:00:{tick:02}"), status]);
    let mut fake = turning(vec![
        tree(0, "Saving"),
        tree(1, "Saving"),
        tree(2, "Failed"),
        tree(3, "Failed"),
    ]);
    let (ran, model) = run(&mut fake, &["done \"saved\""; 9], 3);
    assert_eq!(checks(&ran)[..2], [CHANGED, CHANGED]);
    assert!(model.shown[2].0.contains("the text of #5, #6"));
    assert!(model.shown[2].1.contains("Failed"));
    assert_eq!(ran.end, End::Done("saved".to_owned()));
}

#[test]
fn a_change_of_more_than_texts_is_never_taken_for_a_clock() {
    // A line more, a state that changes, and a value that was not there.
    let mut disabled = with_texts("sam", &["10:00:02"]);
    disabled.children[0].state.enabled = false;
    let mut no_value = with_texts("sam", &["10:00:03"]);
    no_value.children[2].value = None;
    let mut fake = turning(vec![
        with_texts("sam", &["10:00:00"]),
        with_texts("sam", &["10:00:01", "Saved"]),
        disabled,
        no_value,
    ]);
    let (ran, model) = run(&mut fake, &["done \"saved\""; 9], 3);
    assert_eq!(checks(&ran)[..3], [CHANGED; 3]);
    assert!(model.shown[1].0.contains("the window reads otherwise now"));
}

#[test]
fn more_texts_than_the_setting_says_are_no_clock() {
    let tree = |tick: u32| {
        let text = format!("row {tick}");
        with_texts("sam", &[&text, &text, &text, &text])
    };
    let mut fake = turning((0..40).map(tree).collect());
    let (ran, model) = run(&mut fake, &["done \"saved\""; 40], 3);
    assert_eq!(ran.end, End::Steps);
    assert!(model.shown[1].0.contains("the window reads otherwise now"));
    let mut fake = turning((0..40).map(tree).collect());
    let (ran, _) = run(&mut fake, &["done \"saved\""; 40], 4);
    assert_eq!(checks(&ran), [CHANGED, TICKING]);
}

#[test]
fn a_reply_between_two_dones_starts_the_check_again() {
    let replies = [
        "done \"saved\"",
        "click #2",
        "done \"saved\"",
        "done \"saved\"",
    ];
    let (ran, _) = run(&mut clock(40), &replies, 3);
    assert_eq!(checks(&ran), [CHANGED, None, CHANGED, TICKING]);

    let replies = ["done \"saved\"", "hm", "done \"saved\"", "done \"saved\""];
    let (ran, _) = run(&mut clock(40), &replies, 3);
    assert_eq!(checks(&ran), [CHANGED, None, CHANGED, TICKING]);
}

#[test]
fn text_from_the_screen_cannot_write_itself_as_the_same_window() {
    // A name with a quote mark, a backslash and the rest of a line in it.
    let mut fake = turning(vec![
        with_texts("sam", &["a\" click", "b"]),
        with_texts("sam", &["a\\\" click\n #6 text \"b", "b"]),
        with_texts("sam", &["\"", "c", "d"]),
    ]);
    let (ran, model) = run(&mut fake, &["done \"saved\""; 9], 3);
    assert!(model.shown[1].0.contains("since then the text of #5 "));
    assert_eq!(checks(&ran)[..2], [CHANGED, CHANGED]);
    assert!(model.shown[2].0.contains("the window reads otherwise now"));
}
