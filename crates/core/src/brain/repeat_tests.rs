//! Lines that ran and changed nothing are progress once: a model that goes
//! on sending them is told so, and `run.no_progress_turns` ends the task.

use std::time::Duration;

use super::fixtures::{Told, fake, handle, run_in, run_with, tree, unbound, window};
use super::step::End;
use crate::config::{Limits, Run};
use crate::modes::Mode;
use crate::platform::ElementAction;
use crate::platform::fake::Received;

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

const UNCHANGED: &str = "1 of your 1 lines ran; the window below is shown as it was before \
                         these lines, so nothing they did shows in it";

/// The limits with no look for a change after a batch, so that only a
/// `wait` line and a model that thinks take the fake desktop's time.
fn no_change_looks() -> Limits {
    Limits {
        change_looks: 0,
        ..Limits::default()
    }
}

#[test]
fn the_same_line_sent_again_and_again_with_no_effect_ends_the_task() {
    let mut fake = fake();
    // The first reply does the task: the field reads `hello` from then on.
    fake.set_window_after(millis(10), window(), tree("hello"));
    let mut model = Told::new(&[
        "set #4 \"hello\"\nwait 10",
        "set #4 \"hello\"",
        "set #4 \"hello\"",
        "set #4 \"hello\"",
        "set #4 \"hello\"",
        "set #4 \"hello\"",
    ]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    // Every one of them ran.
    assert_eq!(ran.codes(), [None; 5]);
    // The line alone is new once, and then three turns sent it again.
    assert_eq!((ran.end, model.asked()), (End::NoProgress, 5));
    let set = Received::Action(handle(4), ElementAction::SetValue("hello".to_owned()));
    assert_eq!(fake.received(), vec![set; 5]);
    // The model was told that its lines ran, then that they changed
    // nothing, and then not to send them again.
    let answers: Vec<&str> = model.shown.iter().map(|(answer, _)| &**answer).collect();
    assert_eq!(answers[..3], ["", "2 of your 2 lines ran", UNCHANGED]);
    for again in &answers[3..] {
        assert!(
            again.starts_with("1 of your 1 lines ran; the window below is shown as it was")
                && again.contains("you sent these same lines before")
                && again.contains("do not send them again"),
            "{again}"
        );
    }
}

#[test]
fn lines_sent_before_of_the_same_window_are_not_new_in_another_order() {
    let mut fake = fake();
    let mut model = Told::new(&[
        "click #2",
        "set #4 \"\"",
        "click #2",
        "set #4 \"\"",
        "click #2",
        "set #4 \"\"",
    ]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    // Two replies were new, and the three after them were not.
    assert_eq!((ran.end, model.asked()), (End::NoProgress, 5));
}

#[test]
fn a_line_that_changes_the_window_each_time_may_be_sent_again() {
    let mut fake = fake();
    for (after, to) in [
        (10, "a"),
        (20, "ab"),
        (30, "abc"),
        (40, "abcd"),
        (50, "abcde"),
    ] {
        fake.set_window_after(millis(after), window(), tree(to));
    }
    let mut model = Told::new(&[
        "wait 10",
        "wait 10",
        "wait 10",
        "wait 10",
        "wait 10",
        "done \"it reads abcde\"",
    ]);
    // Each look reads the window once, before it changes again.
    let limits = Limits {
        settle_quiet_millis: 0,
        ..no_change_looks()
    };
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let bounds = Run::default();
    let ran = run_in(&mut session, &mut fake, &mut model, &bounds, &limits);

    assert_eq!(ran.end, End::Done("it reads abcde".to_owned()));
    let answers: Vec<&str> = model.shown.iter().map(|(answer, _)| &**answer).collect();
    assert_eq!(answers[1..], ["1 of your 1 lines ran"; 5]);
    assert!(model.shown[5].1.contains("\"To\"=\"abcde\""));
}

#[test]
fn the_count_starts_again_after_a_turn_that_changed_the_window() {
    let mut fake = fake();
    // The window reads otherwise once the model has thought three times.
    fake.set_window_after(millis(30), window(), tree("late"));
    let mut model = Told::new(&["click #2"; 9]).thinking(fake.sleeper(), millis(10));
    let limits = no_change_looks();
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let bounds = Run::default();
    let ran = run_in(&mut session, &mut fake, &mut model, &bounds, &limits);

    // The third turn changed the window after two that did not, so the
    // line was new again in the fourth, and three more ended the task.
    // Had the count gone on, the fourth reply would have been the last.
    assert_eq!((ran.end, model.asked()), (End::NoProgress, 7));
    assert_eq!(model.shown[3].0, "1 of your 1 lines ran");
    assert_eq!(model.shown[4].0, UNCHANGED);
}
