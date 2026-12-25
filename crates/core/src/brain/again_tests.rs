//! A service that fails for a moment is asked again, and nothing else is.

use std::time::{Duration, Instant};

use super::fixtures::{Ran, WINDOW, fake, handle, run_in, unbound};
use super::model::{Model, ModelError, Turn};
use super::step::End;
use crate::config::{Limits, Run};
use crate::modes::Mode;
use crate::platform::ElementAction;
use crate::platform::fake::{FakePlatform, Received};

type Said = Result<&'static str, ModelError>;

/// A model that answers with each of `says` in turn, and keeps the turns it
/// was shown and when.
struct Shaky {
    says: Vec<Said>,
    asked: Vec<(String, Duration)>,
    clock: Box<dyn FnMut() -> Duration>,
}

impl Shaky {
    fn new(fake: &FakePlatform, says: Vec<Said>) -> Self {
        Self {
            says: says.into_iter().rev().collect(),
            asked: Vec::new(),
            clock: Box::new(fake.clock()),
        }
    }

    /// The seconds at which it was asked.
    fn at(&self) -> Vec<u64> {
        self.asked.iter().map(|(_, at)| at.as_secs()).collect()
    }
}

impl Model for Shaky {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        _: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        self.asked.push((turn.message(), (self.clock)()));
        let said = self.says.pop().expect("the test has one more answer");
        said.map(str::to_owned)
    }
}

fn busy() -> Said {
    Err(ModelError::Transient("busy".to_owned()))
}

fn run(fake: &mut FakePlatform, model: &mut Shaky, bounds: &Run) -> Ran {
    let limits = Limits::default();
    let mut session = unbound(Mode::Background, limits.clone(), fake);
    run_in(&mut session, fake, model, bounds, &limits)
}

/// The end of a task whose model was asked in vain.
fn gave_up(why: &str) -> End {
    End::Model(ModelError::Transient(why.to_owned()))
}

#[test]
fn a_service_that_fails_for_a_moment_does_not_end_the_run() {
    let mut fake = fake();
    let says = vec![busy(), busy(), Ok("click #2"), busy(), Ok("done \"saved\"")];
    let mut model = Shaky::new(&fake, says);
    let ran = run(&mut fake, &mut model, &Run::default());
    assert_eq!(ran.end, End::Done("saved".to_owned()));
    // The line ran once, and a reply that came later is one step.
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!((fake.received(), ran.steps.len()), (&[press][..], 2));
    // The same turn each time, after a pause that grows and starts anew
    // with the next reply.
    assert_eq!(model.asked[0].0, model.asked[2].0);
    assert_eq!(model.at()[..3], [0, 1, 3]);
    assert_eq!(model.at()[4] - model.at()[3], 1);
}

#[test]
fn it_is_asked_again_a_set_number_of_times() {
    let mut fake = fake();
    let mut model = Shaky::new(&fake, vec![busy(); 9]);
    let ran = run(&mut fake, &mut model, &Run::default());
    assert_eq!(ran.end, gave_up("busy. It was asked 3 times (run.retries)"));
    assert_eq!(model.at(), [0, 1, 3]);

    let never = Run {
        retries: 0,
        ..Run::default()
    };
    let mut model = Shaky::new(&fake, vec![busy(); 9]);
    let ran = run(&mut fake, &mut model, &never);
    assert_eq!((ran.end, model.asked.len()), (gave_up("busy"), 1));
}

#[test]
fn an_error_that_will_not_pass_ends_the_run_at_once() {
    let mut fake = fake();
    let refused = ModelError::Final("no such model".to_owned());
    let says = vec![busy(), Err(refused.clone()), Ok("click #2")];
    let mut model = Shaky::new(&fake, says);
    let ran = run(&mut fake, &mut model, &Run::default());
    assert_eq!((ran.end, model.asked.len()), (End::Model(refused), 2));
}

/// The settings with a pause of a minute.
fn slow() -> Run {
    Run {
        retry_millis: 60_000,
        ..Run::default()
    }
}

#[test]
fn the_stop_key_ends_the_pause() {
    let mut fake = fake();
    // The first looks at the key see no press, and a later one sees two.
    for _ in 0..10 {
        fake.press(&[]);
    }
    let start = Instant::now();
    fake.press(&[start, start + Duration::from_millis(300)]);
    let mut model = Shaky::new(&fake, vec![busy(); 9]);
    let ran = run(&mut fake, &mut model, &slow());
    assert_eq!((ran.end, model.asked.len()), (End::Stopped, 1));
    assert!(fake.slept() < Duration::from_secs(1), "{:?}", fake.slept());
    assert!(fake.received().is_empty());
}

#[test]
fn the_time_of_the_run_ends_the_pause() {
    let mut fake = fake();
    let bounds = Run {
        max_millis: 5_000,
        ..slow()
    };
    let mut model = Shaky::new(&fake, vec![busy(); 9]);
    let ran = run(&mut fake, &mut model, &bounds);
    assert_eq!((ran.end, model.asked.len()), (End::Time, 1));
    assert_eq!(fake.slept(), Duration::from_secs(5));
}

#[test]
fn a_window_that_closed_in_the_pause_is_acted_on_by_nothing() {
    let mut fake = fake();
    fake.close_window_after(Duration::from_millis(500), WINDOW);
    let says = vec![busy(), Ok("click #2"), Ok("fail \"it is gone\"")];
    let mut model = Shaky::new(&fake, says);
    let ran = run(&mut fake, &mut model, &Run::default());
    assert_eq!(ran.end, End::Failed("it is gone".to_owned()));
    assert!(fake.received().is_empty());
}
