//! A session among other agents: it claims its window before it acts, and
//! a stop from outside has the force of the stop key.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use super::Session;
use super::fixtures::{MODES, WINDOW, batch, fake, session, stop_code};
use crate::agents::fixtures::Folder;
use crate::agents::{State, list, stop};
use crate::config::Safety;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;

const OUTSIDE: &str = "the person stopped this session from outside, with `offhand stop`; it \
                       runs nothing more";

/// A session of one more agent of `folder`, and the number of its snapshot.
fn agent(folder: &Folder, mode: Mode, fake: &mut FakePlatform) -> (Session, u64) {
    let mut session = session(mode).with_seat(Some(folder.agent("a")));
    let number = session.observe(fake).unwrap().0;
    (session, number)
}

/// Whether one more agent of `folder` gets the fixture window.
fn is_free(folder: &Folder) -> bool {
    let claimed = folder.agent("b").claim(WINDOW, &mut |_| Ok(Vec::new()));
    claimed.is_ok()
}

/// What the agents of `folder` do.
fn states(folder: &Folder) -> Vec<State> {
    let agents = list(folder.path()).unwrap();
    agents.iter().map(|agent| agent.state).collect()
}

#[test]
fn a_window_another_session_works_is_refused_before_any_line_runs() {
    let folder = Folder::new("session-claim");
    let (mut one, mut two) = (fake(), fake());
    let (mut first, seen_first) = agent(&folder, Mode::Background, &mut one);
    let (mut second, seen_second) = agent(&folder, Mode::Drive, &mut two);
    // Reading and waiting claim nothing.
    first.run(&mut one, seen_first, &batch("wait 1")).unwrap();
    assert!(is_free(&folder));
    second
        .run(&mut two, seen_second, &batch("click #2"))
        .unwrap();
    assert!(!is_free(&folder) && !second.kept_off());
    let error = first
        .run(&mut one, seen_first, &batch("wait 1\nclick #2"))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(error.message.contains("agent 2 (a); nothing was run"));
    assert!(one.received().is_empty() && first.kept_off());
    assert_eq!(states(&folder), [State::Ready, State::Ready]);
    // It still reads the window, and `wait` and `open` need no claim.
    let (seen, _) = first.observe(&mut one).unwrap();
    first.run(&mut one, seen, &batch("wait 1")).unwrap();
    drop(second);
    first.run(&mut one, seen, &batch("click #2")).unwrap();
    assert_eq!(one.received().len(), 1);
}

#[test]
fn a_dry_run_claims_nothing_and_says_nothing() {
    let folder = Folder::new("session-dry");
    let mut fake = fake();
    let (mut dry, number) = agent(&folder, Mode::DryRun, &mut fake);
    dry.run(&mut fake, number, &batch("click #2")).unwrap();
    assert!(is_free(&folder));
    // Nor does it ask: another agent has the window.
    folder
        .agent("b")
        .claim(WINDOW, &mut |_| Ok(Vec::new()))
        .unwrap();
    dry.run(&mut fake, number, &batch("click #2")).unwrap();
}

#[test]
fn a_stop_from_outside_ends_a_long_wait() {
    for mode in MODES.into_iter().filter(|mode| *mode != Mode::DryRun) {
        let folder = Folder::new(&format!("session-wait-{}", mode.as_str()));
        let mut fake = fake();
        let slept = Rc::new(Cell::new(Duration::ZERO));
        let (count, path) = (slept.clone(), folder.path().to_path_buf());
        // Half a second into the wait somebody stops it.
        let session = session(mode).with_pause(move |slice| {
            count.set(count.get() + slice);
            if count.get() == Duration::from_millis(500) {
                let agents = list(&path).unwrap();
                assert_eq!(agents[0].state, State::Working);
                stop(&path, Some(1)).unwrap();
            }
        });
        let mut session = session.with_seat(Some(folder.agent("a")));
        let number = session.observe(&mut fake).unwrap().0;
        let lines = batch("wait 10000\nclick #2");
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
        assert_eq!(result.stopped.unwrap().error.message, OUTSIDE);
        assert!(slept.get() <= Duration::from_millis(600), "{slept:?}");
        assert!(session.stopped());
        assert!(fake.received().is_empty());
    }
}

#[test]
fn a_stop_between_two_calls_refuses_every_one_after_it() {
    let folder = Folder::new("session-idle");
    let mut fake = fake();
    let (session, _) = agent(&folder, Mode::Background, &mut fake);
    // The settings of another key change nothing of it.
    let mut session = session.with_confirmation(&Safety::default());
    let number = session.observe(&mut fake).unwrap().0;
    session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert!(!is_free(&folder));
    stop(folder.path(), None).unwrap();
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert_eq!(result.stopped.unwrap().error.message, OUTSIDE);
    assert_eq!(fake.received().len(), 1);
    // Its window is free, though the session lives on.
    assert!(is_free(&folder));
    let again = session.run(&mut fake, number, &batch("click #2"));
    assert_eq!(again.unwrap_err().message, OUTSIDE);
    assert_eq!(session.observe(&mut fake).unwrap_err().message, OUTSIDE);
    assert_eq!(session.may_act(&mut fake).unwrap_err().message, OUTSIDE);
    assert!(session.resume(&mut fake).is_err());
    assert_eq!(states(&folder), [State::Stopped]);
}
