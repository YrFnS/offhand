//! The time of a run and the questions it puts to the person are bounded.

use std::time::Duration;

use super::fixtures::{Ran, Told, fake, handle, rules, run_in, unbound};
use super::model::{Model, ModelError, Turn};
use super::step::{End, Took};
use crate::config::{Actions, Allow, Drive, Limits, Run, Safety};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction};
use crate::session::Session;

const SECOND: Duration = Duration::from_secs(1);

/// The settings with `max_millis` seconds of `seconds`.
fn seconds(seconds: u64) -> Run {
    Run {
        max_millis: seconds * 1000,
        ..Run::default()
    }
}

fn run(fake: &mut FakePlatform, model: &mut dyn Model, bounds: &Run) -> Ran {
    let limits = Limits::default();
    let mut session = unbound(Mode::Background, limits.clone(), fake)
        .with_questions(bounds.max_questions)
        .with_confirmation(&Safety::default());
    run_in(&mut session, fake, model, bounds, &limits)
}

#[test]
fn a_run_of_wait_lines_ends_when_its_time_is_over() {
    let mut fake = fake();
    // Each reply waits for 50 s: at the default steps, 25 minutes.
    let replies: Vec<String> = (0..30)
        .map(|step| format!("wait {}\n{}", 9_000 + step, "wait 10000\n".repeat(4)))
        .collect();
    let replies: Vec<&str> = replies.iter().map(String::as_str).collect();
    let mut model = Told::new(&replies);
    let ran = run(&mut fake, &mut model, &seconds(75));
    assert_eq!((ran.end, model.asked()), (End::Time, 2));
    // The line that ran then ended, and no line after it ran.
    let Took::Lines { answer, .. } = &ran.steps[1].took else {
        panic!("{:?}", ran.steps[1].took)
    };
    let stopped = answer.as_ref().unwrap().stopped.as_ref().unwrap();
    assert_eq!((stopped.line, stopped.error.code), (4, ErrorCode::Refused));
    assert!(fake.slept() < 86 * SECOND, "{:?}", fake.slept());
}

#[test]
fn no_reply_is_asked_for_once_the_time_is_over() {
    let mut fake = fake();
    let mut model = Told::new(&["wait 1000"; 9]);
    let ran = run(&mut fake, &mut model, &seconds(1));
    assert_eq!((ran.end, model.asked()), (End::Time, 1));
}

/// A model that never answers: it waits, on the fake desktop's clock, until
/// `stopped` says to give up.
struct Silent(Box<dyn FnMut(Duration)>);

impl Model for Silent {
    fn reply(
        &mut self,
        _: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        for _ in 0..1000 {
            if stopped() {
                return Err(ModelError::Final("given up".to_owned()));
            }
            (self.0)(SECOND);
        }
        Err(ModelError::Final("it was never told to give up".to_owned()))
    }
}

#[test]
fn a_model_that_is_awaited_when_the_time_is_over_is_given_up() {
    let mut fake = fake();
    let mut model = Silent(Box::new(fake.sleeper()));
    let ran = run(&mut fake, &mut model, &seconds(60));
    assert_eq!((ran.end, ran.steps.len()), (End::Time, 0));
    assert_eq!(fake.slept(), 60 * SECOND);
}

#[test]
fn a_done_that_came_in_time_is_still_held_against_a_look() {
    let mut fake = fake();
    let mut model = Told::new(&["done \"saved\""]).thinking(fake.sleeper(), SECOND);
    let ran = run(&mut fake, &mut model, &seconds(1));
    assert_eq!(ran.end, End::Done("saved".to_owned()));
}

#[test]
fn the_questions_of_a_run_are_counted_and_the_next_one_ends_it() {
    let mut fake = fake();
    for _ in 0..9 {
        fake.answer(Answer::Yes);
    }
    let bounds = Run {
        max_questions: 3,
        ..Run::default()
    };
    // Two in one batch, and two in the next.
    let mut model = Told::new(&["click #3\nclick #3\nclick #2", "click #3\nclick #3"]);
    let ran = run(&mut fake, &mut model, &bounds);
    let End::NeedsConfirm(asked) = &ran.end else {
        panic!("{:?}", ran.end)
    };
    assert!(
        asked.contains("this run may put 3 questions to them, and has"),
        "{asked}"
    );
    assert_eq!(fake.asked().len(), 3);
    let press = |id| Received::Action(handle(id), ElementAction::Press);
    let pressed = [press(3), press(3), press(2), press(3)];
    assert_eq!(fake.received(), pressed);
}

#[test]
fn a_run_that_may_ask_nothing_asks_nothing() {
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let bounds = Run {
        max_questions: 0,
        ..Run::default()
    };
    let ran = run(&mut fake, &mut Told::new(&["click #3"]), &bounds);
    assert!(matches!(ran.end, End::NeedsConfirm(_)), "{:?}", ran.end);
    assert!(fake.asked().is_empty() && fake.received().is_empty());
}

#[test]
fn the_question_about_real_input_is_one_of_them() {
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let limits = Limits::default();
    let drive = Drive {
        allow: Allow::Ask,
        ..Drive::default()
    };
    let bounds = Run::default();
    let mut session = Session::unbound(Mode::Auto, rules(), limits.clone(), Actions::default())
        .with_pause(fake.sleeper())
        .with_clock(fake.clock())
        .with_person(&drive)
        .with_questions(0);
    let mut model = Told::new(&["key tab", "fail \"no\""]);
    let ran = run_in(&mut session, &mut fake, &mut model, &bounds, &limits);
    assert_eq!(ran.codes()[0], Some(ErrorCode::NeedsDrive));
    assert!(fake.asked().is_empty() && fake.received().is_empty());
}
