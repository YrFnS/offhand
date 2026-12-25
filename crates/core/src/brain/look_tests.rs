//! A look that could not read the window agrees with no `done`: while no
//! window is read, only `fail` or a limit ends the task.

use std::time::Duration;

use super::fixtures::{TASK, Told, WINDOW, fake, rules, run_with};
use super::step::{Check, End, Step, Took};
use super::task::{Task, run};
use crate::config::{Actions, Limits, Run};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::Platform;
use crate::platform::fake::FakePlatform;
use crate::session::Session;

/// Every step a `done` that a look could not hold.
fn all_unread(steps: &[Step]) -> bool {
    steps.iter().all(|step| {
        matches!(
            step.took,
            Took::Done {
                check: Check::Unread,
                ..
            }
        )
    })
}

/// Runs the task on the agent's own desktop, which never gets a window,
/// with `replies` and the settings `bounds`.
fn with_no_window(replies: &[&str], bounds: &Run) -> (End, Vec<Step>, Told, FakePlatform) {
    let mut fake = FakePlatform::new();
    let limits = Limits::default();
    let mut session = Session::unbound(
        Mode::Background,
        rules(),
        limits.clone(),
        Actions::default(),
    )
    .with_pause(fake.sleeper())
    .on_desktop(Desktop::Own)
    .expect("background mode takes the agent's own desktop");
    let mut model = Told::new(replies);
    let task = Task {
        words: TASK,
        run: bounds,
        limits: &limits,
        app: None,
        pictures: None,
        plain: true,
        typed: &|| None,
    };
    let mut none = |_: &dyn Platform, _: Vec<_>| -> Result<_, Error> {
        Err(Error::new(ErrorCode::StaleRef, "no window is there yet"))
    };
    let mut steps = Vec::new();
    let told = &mut |step| steps.push(step);
    let end = run(&task, &mut session, &mut fake, &mut model, &mut none, told).end;
    (end, steps, model, fake)
}

#[test]
fn done_with_no_window_is_never_taken() {
    let (end, steps, model, fake) = with_no_window(&["done \"all saved\""; 9], &Run::default());
    // Every look failed the same way: no progress, and no `done` held.
    assert_eq!((end, model.asked()), (End::NoProgress, 3));
    assert_eq!(steps.len(), 3);
    assert!(all_unread(&steps), "{steps:?}");
    assert!(fake.received().is_empty() && fake.opened().is_empty());
    // The model was told that the window could not be read, and why.
    let (answer, screen) = &model.shown[1];
    assert!(
        answer
            .starts_with("you said the task is done (all saved), and the window could not be read"),
        "{answer}"
    );
    assert!(answer.contains("`done` is not taken"), "{answer}");
    assert_eq!(
        screen,
        "the window cannot be read: stale_ref: no window is there yet\n"
    );
}

#[test]
fn with_no_window_only_fail_or_a_limit_ends_the_task() {
    let replies = ["done \"all saved\"", "fail \"no app is open\""];
    let (end, steps, ..) = with_no_window(&replies, &Run::default());
    assert_eq!(end, End::Failed("no app is open".to_owned()));
    assert!(all_unread(&steps[..1]));

    let two = Run {
        max_steps: 2,
        ..Run::default()
    };
    let (end, steps, model, _) = with_no_window(&["done \"all saved\""; 9], &two);
    assert_eq!((end, model.asked()), (End::Steps, 2));
    assert!(all_unread(&steps));
}

#[test]
fn done_is_not_taken_when_the_window_is_gone_on_the_fresh_look() {
    let mut fake = fake();
    // The window closes while the model writes its first reply.
    fake.close_window_after(Duration::from_millis(10), WINDOW);
    let mut model =
        Told::new(&["done \"saved\""; 9]).thinking(fake.sleeper(), Duration::from_millis(10));
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    // The first `done` was said of a window that was read, and the look
    // after could not read it: not taken. The window stays gone, so the
    // looks after read nothing new, and the task stops for no progress.
    assert!(model.shown[0].1.starts_with("#1 window \"Mail\"\n"));
    assert!(
        model.shown[1]
            .1
            .starts_with("the window cannot be read: stale_ref: "),
        "{}",
        model.shown[1].1
    );
    assert!(all_unread(&ran.steps), "{:?}", ran.steps);
    assert_eq!(ran.end, End::NoProgress);
    assert!(fake.received().is_empty());
}
