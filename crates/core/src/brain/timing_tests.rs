//! Each part of a step is timed on the session's clock, which here is the
//! time the fake desktop has slept: the model thinks, a `wait` waits, and
//! the look after a batch pauses between its looks.

use std::time::Duration;

use super::fixtures::{Told, fake, run_in, run_with, tree, unbound, window};
use super::model::{Model, ModelError, Turn};
use super::step::{End, Took};
use super::timing::{Timing, Tokens};
use crate::config::{Limits, Run};
use crate::modes::Mode;

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A model that the test reaches over a way that takes `way` of each reply.
struct Far {
    told: Told,
    way: Duration,
}

impl Model for Far {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        self.told.reply(turn, stopped)
    }

    fn transport(&self) -> Option<Duration> {
        Some(self.way)
    }
}

#[test]
fn each_part_of_each_step_is_timed_and_what_did_not_happen_is_absent() {
    let mut fake = fake();
    // The field reads otherwise once the desktop has slept 190 ms: the
    // second look after the click, 150 ms after the first.
    fake.set_window_after(millis(190), window(), tree("Sam"));
    let model = Told::new(&["click #2", "wait 25", "done \"saved\""]);
    let mut model = model.thinking(fake.sleeper(), millis(40));
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert_eq!(ran.end, End::Done("saved".to_owned()));
    let timings: Vec<Timing> = ran.steps.iter().map(|step| step.timing).collect();
    let step = |observe, dispatch, response| Timing {
        observe: millis(observe),
        transport: None,
        inference: millis(40),
        dispatch,
        response,
        tokens: None,
    };
    assert_eq!(
        timings,
        [
            // The click acts at once, and the look after it took 150 ms.
            step(0, Some(Duration::ZERO), Some(millis(150))),
            // The window had changed, so it was read until it read the same
            // for 150 ms. A pause acts on nothing, so nothing looked after it.
            step(150, Some(millis(25)), None),
            // `done` sends no lines.
            step(0, None, None),
        ]
    );
    // The look that held `done` is the one no step used.
    assert_eq!(ran.last_look, Some(Duration::ZERO));
}

#[test]
fn the_way_to_the_model_is_taken_out_of_its_reply_time() {
    let mut fake = fake();
    let told = Told::new(&["fail \"no draft\""]).thinking(fake.sleeper(), millis(40));
    let mut model = Far {
        told,
        way: millis(15),
    };
    let ran = run_with(Mode::DryRun, &mut fake, &mut model);
    assert_eq!(ran.end, End::Failed("no draft".to_owned()));
    let timing = ran.steps[0].timing;
    assert_eq!(timing.transport, Some(millis(15)));
    assert_eq!(timing.inference, millis(25));
    assert!(matches!(ran.steps[0].took, Took::Fail(_)));
    // `fail` ends the task inside the step that used its look.
    assert_eq!(ran.last_look, None);
}

/// A model whose service counted what its first reply cost, and no other.
struct Counted {
    told: Told,
    spent: Option<Tokens>,
}

impl Model for Counted {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        self.told.reply(turn, stopped)
    }

    fn tokens(&mut self) -> Option<Tokens> {
        self.spent.take()
    }
}

#[test]
fn a_step_holds_what_its_reply_cost_and_nothing_where_nothing_was_counted() {
    let mut fake = fake();
    let spent = Tokens {
        input: 900,
        output: 12,
    };
    let mut model = Counted {
        told: Told::new(&["wait 1", "fail \"no draft\""]),
        spent: Some(spent),
    };
    let ran = run_with(Mode::DryRun, &mut fake, &mut model);
    assert_eq!(ran.end, End::Failed("no draft".to_owned()));
    let tokens: Vec<_> = ran.steps.iter().map(|step| step.timing.tokens).collect();
    // Absent, which is not zero, and not what the step before it cost.
    assert_eq!(tokens, [Some(spent), None]);
}

#[test]
fn a_dry_run_times_its_lines_and_never_a_look_after_them() {
    let mut fake = fake();
    let mut model = Told::new(&["click #2\nwait 30", "fail \"done judging\""]);
    let ran = run_with(Mode::DryRun, &mut fake, &mut model);
    let timing = ran.steps[0].timing;
    // A dry run waits for nothing either.
    assert_eq!(timing.dispatch, Some(Duration::ZERO));
    assert_eq!(timing.response, None);
}

#[test]
fn a_limit_or_a_model_with_no_reply_leaves_the_last_look_unused() {
    let limits = Limits::default();
    for (replies, bounds, end) in [
        (
            &["wait 1"][..],
            Run {
                max_steps: 1,
                ..Run::default()
            },
            End::Steps,
        ),
        (
            &[][..],
            Run::default(),
            End::Model(ModelError::Final(String::new())),
        ),
    ] {
        let mut fake = fake();
        let mut session = unbound(Mode::Background, limits.clone(), &fake);
        let mut model = Told::new(replies);
        let ran = run_in(&mut session, &mut fake, &mut model, &bounds, &limits);
        assert_eq!(
            std::mem::discriminant(&ran.end),
            std::mem::discriminant(&end)
        );
        assert_eq!(ran.last_look, Some(Duration::ZERO), "{end:?}");
    }
}

#[test]
fn a_reply_that_runs_nothing_has_no_dispatch_and_uses_its_look() {
    let mut fake = fake();
    let bounds = Run {
        ask_again: 0,
        ..Run::default()
    };
    let limits = Limits::default();
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let mut model = Told::new(&["I am not sure."]);
    let ran = run_in(&mut session, &mut fake, &mut model, &bounds, &limits);
    assert_eq!(ran.end, End::NoCommand);
    assert_eq!(ran.steps[0].timing.dispatch, None);
    assert_eq!(ran.last_look, None);
}
