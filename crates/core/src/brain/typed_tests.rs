//! A task the person types during a run takes the place of the old one from
//! the next step on, whatever the old one came to.

use std::cell::Cell;

use super::fixtures::{Ran, TASK, Told, fake, unbound, window};
use super::step::{End, Took};
use super::task::{Task, run};
use crate::config::{Limits, Run};
use crate::error::Error;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Platform, Window};

/// Runs `TASK`, and has the person type `new` once `after` steps were told.
fn work(model: &mut Told, after: usize, new: &str, bounds: &Run) -> (Ran, FakePlatform) {
    model.one_task = false;
    let mut fake = fake();
    let limits = Limits::default();
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let (taken, told) = (Cell::new(false), Cell::new(0));
    let typed = || (told.get() == after && !taken.replace(told.get() == after)).then(|| new.into());
    let task = Task {
        words: TASK,
        run: bounds,
        limits: &limits,
        app: None,
        pictures: None,
        plain: true,
        typed: &typed,
    };
    let mut steps = Vec::new();
    let mut given = |_: &dyn Platform, _: Vec<Window>| -> Result<_, Error> { Ok(window()) };
    let ended = run(
        &task,
        &mut session,
        &mut fake,
        model,
        &mut given,
        &mut |step| {
            steps.push(step);
            told.set(steps.len());
        },
    );
    let ran = Ran {
        end: ended.end,
        last_look: ended.last_look,
        steps,
    };
    (ran, fake)
}

const NEW: &str = "write to Ana, not to Sam";

#[test]
fn the_next_turn_is_of_the_new_task_and_says_what_became_of_the_last_lines() {
    let mut model = Told::new(&["set #4 \"Sam\"", "set #4 \"Ana\"", "fail \"no\""]);
    let (ran, _) = work(&mut model, 1, NEW, &Run::default());
    assert_eq!(model.tasks, [TASK, NEW, NEW]);
    let (answer, _) = &model.shown[1];
    assert!(answer.starts_with("1 of your 1 lines ran"), "{answer}");
    assert!(answer.contains("Then the person gave you the task above"));
    // It is said once, and the lines of before are still shown.
    assert!(!model.shown[2].0.contains("the person gave you"));
    assert!(model.earlier[1].contains("set #4 \"Sam\""));
    assert_eq!(ran.steps.len(), 3);
}

#[test]
fn one_typed_before_the_first_reply_is_the_task_of_that_reply() {
    let mut model = Told::new(&["fail \"no\""]);
    work(&mut model, 0, NEW, &Run::default());
    assert_eq!(model.tasks, [NEW]);
    assert!(model.shown[0].0.starts_with("Then the person gave you"));
}

#[test]
fn an_old_task_that_ended_meanwhile_does_not_end_the_run() {
    // The person types after the reply was told, and so before the run ends.
    for (reply, said) in [
        (
            "fail \"no Sam\"",
            "you said that task cannot be done (no Sam)",
        ),
        ("done \"saved\"", "you said that task is done (saved)"),
    ] {
        let mut model = Told::new(&[reply, "fail \"over\""]);
        let (ran, _) = work(&mut model, 1, NEW, &Run::default());
        assert_eq!(ran.end, End::Failed("over".to_owned()), "{reply}");
        assert_eq!(model.tasks, [TASK, NEW]);
        assert!(model.shown[1].0.starts_with(said), "{}", model.shown[1].0);
    }
}

#[test]
fn a_new_task_is_given_its_own_tries_and_no_more_steps() {
    let bounds = Run {
        ask_again: 0,
        max_steps: 2,
        ..Run::default()
    };
    let mut model = Told::new(&["what?", "set #4 \"Ana\"", "fail \"never asked\""]);
    let (ran, _) = work(&mut model, 1, NEW, &bounds);
    assert_eq!(ran.end, End::Steps);
    assert_eq!(model.tasks, [TASK, NEW]);
}

#[test]
fn a_new_task_can_be_a_plain_command() {
    let mut model = Told::new(&["set #4 \"Sam\""]);
    let (ran, _) = work(&mut model, 1, "click save draft", &Run::default());
    assert!(matches!(ran.end, End::Done(_)), "{:?}", ran.end);
    assert_eq!(model.asked(), 1);
    assert!(ran.steps[1].plain);
    assert!(matches!(ran.steps[1].took, Took::Lines { .. }));
}
