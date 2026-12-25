//! What is drawn for the person before a line acts, and that nothing is by
//! default, on the agent's own desktop, and where a frame would mislead.

use std::time::Duration;

use super::Session;
use super::fixtures::{MODES, batch, fake, session, session_with, stop_code};
use crate::config::{Limits, Marks};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Colour, Drawing};

fn marks() -> Marks {
    Marks {
        next_action: true,
        state: true,
        ..Marks::default()
    }
}

fn run(session: &mut Session, fake: &mut FakePlatform, lines: &str) -> super::BatchResult {
    let (number, _) = session.observe(fake).expect("the window is read");
    let ran = session.run(fake, number, &batch(lines));
    ran.expect("it runs")
}

/// Each drawing as whether it has a frame, and what its bar says.
fn told(fake: &mut FakePlatform) -> Vec<(bool, String)> {
    let drawn = fake.person().drawn().iter();
    let bar = |drawing: &Drawing| drawing.labels.first().map(|label| label.text.clone());
    drawn
        .map(|one| (!one.forms.is_empty(), bar(one).unwrap_or_default()))
        .collect()
}

#[test]
fn the_element_has_a_frame_before_the_line_runs_and_none_after() {
    let mut fake = fake();
    fake.set_covers(&[]);
    let mut session = session_with(Mode::Background, Limits::default())
        .with_marks(&marks())
        .with_pause(fake.sleeper());
    let ran = run(&mut session, &mut fake, "click #2\nset #4 \"secret\"");
    assert_eq!(ran.stopped, None);
    let stops = "(esc 2 times stops it)";
    let told = told(&mut fake);
    assert_eq!(told.len(), 3, "{told:?}");
    let first = format!("offhand  line 1: click \"Save draft\"  {stops}");
    assert_eq!(told[0], (true, first));
    let second = &told[1];
    assert!(second.0 && second.1.contains("line 2: set"), "{second:?}");
    assert!(!second.1.contains("secret"), "no typed text: {second:?}");
    let last = format!("offhand  waits for the agent  {stops}");
    assert_eq!(told[2], (false, last));
    let shown = Duration::from_millis(2 * 400);
    assert!(fake.slept() >= shown, "it stood: {:?}", fake.slept());
}

#[test]
fn by_default_and_in_a_dry_run_nothing_is_drawn_and_nothing_waits() {
    for mode in MODES {
        let mut fake = fake();
        let mut session = session(mode).with_pause(fake.sleeper());
        run(&mut session, &mut fake, "click #2");
        assert!(fake.person().drawn().is_empty(), "{mode:?}");
    }
    let mut fake = fake();
    let mut dry = session(Mode::DryRun).with_marks(&marks());
    run(&mut dry, &mut fake, "click #2");
    assert!(fake.person().drawn().is_empty());
    let mut own = session(Mode::Background)
        .with_marks(&marks())
        .on_desktop(Desktop::Own)
        .expect("a session there");
    run(&mut own, &mut fake, "click #2");
    assert!(fake.person().drawn().is_empty(), "the watch shows that one");
}

#[test]
fn no_frame_is_drawn_over_a_window_that_covers_the_element() {
    let mut fake = fake();
    let whole = super::fixtures::window().bounds;
    fake.set_covers(&[whole]);
    let mut session = session(Mode::Background).with_marks(&marks());
    let ran = run(&mut session, &mut fake, "click #2");
    assert_eq!(ran.stopped, None, "background mode acts behind it");
    assert!(told(&mut fake).iter().all(|(frame, _)| !frame));
}

#[test]
fn the_stop_key_ends_the_wait_before_the_line_runs() {
    let mut fake = fake();
    fake.set_covers(&[]);
    let now = std::time::Instant::now();
    let mut session = session(Mode::Background).with_marks(&marks());
    let (number, _) = session.observe(&mut fake).expect("the window is read");
    // The looks before the batch and the line see none.
    fake.press(&[]);
    fake.press(&[]);
    fake.press(&[now, now]);
    let ran = session.run(&mut fake, number, &batch("click #2"));
    let ran = ran.expect("the batch stops");
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    assert!(fake.received().is_empty());
    let last = fake.person().drawn().last().expect("a drawing").clone();
    let bar = last.labels.first().expect("the bar");
    assert_eq!(
        (bar.text.as_str(), bar.colour),
        ("offhand  stopped", Colour::Red)
    );
}

#[test]
fn a_desktop_that_nothing_can_be_drawn_on_is_said_once_and_stops_nothing() {
    let mut fake = fake();
    fake.person().cannot_draw();
    let mut session = session(Mode::Background).with_marks(&marks());
    let first = run(&mut session, &mut fake, "click #2");
    assert_eq!((first.done, &first.stopped), (1, &None));
    assert!(first.notes[0].contains("is not drawn"), "{:?}", first.notes);
    let second = run(&mut session, &mut fake, "click #2");
    assert!(second.notes.is_empty(), "{:?}", second.notes);
}
