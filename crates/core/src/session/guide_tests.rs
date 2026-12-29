//! Guide mode acts on nothing, whatever the line, and draws only where the
//! element shows.

use super::fixtures::{batch, fake, session, stop_code, window};
use super::guide::held_to_guide;
use super::{BatchResult, Session};
use crate::actions::Command;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, Platform};

fn guide() -> (Session, FakePlatform) {
    let mut fake = fake();
    fake.set_covers(&[]);
    (session(Mode::Guide), fake)
}

fn go(session: &mut Session, fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let (number, _) = session.observe(fake).expect("the window is read");
    let ran = session.run(fake, number, &batch(lines));
    ran.expect("the batch runs")
}

/// Every line that acts, each of which the fixture window could take.
const ACTS: [&str; 22] = [
    "click #2",
    "click \"Save draft\"",
    "click 10,10",
    "move #2",
    "drag #2 #3",
    "scroll down",
    "scroll #2 down 1",
    "type \"x\"",
    "set #4 \"x\"",
    "key ctrl+s",
    "hold shift",
    "release",
    "focus #4",
    "toggle #5",
    "window front",
    "window minimize",
    "open \"Mail\"",
    "open \"https://example.com\"",
    "close \"Mail\"",
    "upload \"/etc/hostname\"",
    "clipboard get",
    "clipboard set \"x\"",
];

#[test]
fn every_line_that_acts_is_refused_and_nobody_is_asked() {
    for line in ACTS {
        let (mut session, mut fake) = guide();
        fake.answer(Answer::Yes);
        let picture = line == "click 10,10";
        let (number, _) = session.observe(&mut fake).expect("the window is read");
        match session.run(&mut fake, number, &batch(line)) {
            Ok(ran) => {
                assert_eq!((ran.done, stop_code(&ran)), (0, Some(ErrorCode::Refused)));
                let stop = ran.stopped.expect("a stop").error.message;
                assert!(stop.contains("guide mode"), "{line}: {stop}");
                assert!(!ran.began, "{line}");
            }
            // The batch as a whole: a point needs a picture, and `release`
            // something held.
            Err(error) => assert!(picture || line == "release", "{line}: {error}"),
        }
        untouched(&mut fake, line);
    }
}

/// Nothing of `line` reached the platform or the person.
fn untouched(fake: &mut FakePlatform, line: &str) {
    assert!(fake.received().is_empty(), "{line}");
    assert!(
        fake.asked().is_empty() && fake.opened().is_empty(),
        "{line}"
    );
    assert!(
        fake.uploaded().is_empty() && fake.closed().is_empty(),
        "{line}"
    );
    assert!(fake.window_changes().is_empty(), "{line}");
    assert!(fake.person().drawn().is_empty(), "{line}");
}

/// Whether `command` only shows, waits or asks. Every other one acts, and so
/// does a new one until it is named here.
fn shows(command: &Command) -> bool {
    if let Command::Named(named) = command {
        return shows(named.line());
    }
    matches!(
        command,
        Command::Shape(_)
            | Command::Clear
            | Command::Wait { .. }
            | Command::WaitFor { .. }
            | Command::Confirm { .. }
    )
}

/// The grammar's golden file holds each form of each command, so a new command
/// is tried here once it is in the grammar, with no list of this test's own
/// to add it to.
#[test]
fn every_acting_line_of_the_grammar_is_refused() {
    let golden = include_str!("../../tests/golden/grammar.txt");
    let forms = golden.lines().filter_map(|line| line.split_once(" => "));
    let (mut acting, mut showing) = (0, 0);
    for (_, line) in forms.filter(|(_, form)| !form.starts_with("error: ")) {
        let command = batch(line).remove(0);
        let held = held_to_guide(Mode::Guide, &command);
        if shows(&command) {
            assert!(held.is_ok(), "{line}");
            showing += 1;
            continue;
        }
        acting += 1;
        let code = held.err().map(|error| error.code);
        assert_eq!(code, Some(ErrorCode::Refused), "{line}");
        // Through a session it does nothing, whatever else is wrong with it:
        // most of these name an element that the fixture window has not. The
        // way in is the one for lines from outside, which may open an app.
        let (mut session, mut fake) = guide();
        fake.answer(Answer::Yes);
        let (number, _) = session.observe(&mut fake).expect("the window is read");
        let mut none = |_: &dyn Platform, _: Vec<_>| panic!("no window is brought");
        let ran = session.run_opening(&mut fake, number, &[command], &mut none);
        assert!(ran.ok().is_none_or(|ran| ran.done == 0), "{line}");
        untouched(&mut fake, line);
    }
    assert!(
        acting > 60 && showing > 10,
        "the golden file lost its lines"
    );
}

#[test]
fn shapes_add_up_until_they_are_cleared() {
    let (mut session, mut fake) = guide();
    let lines = "circle #2 \"Save it\" blue\narrow \"Send\"\nwait 5\nnote #4 \"Your name\"";
    let ran = go(&mut session, &mut fake, lines);
    assert_eq!((ran.done, ran.stopped), (4, None));
    let count = |fake: &mut FakePlatform| {
        let drawn = fake.person().drawn();
        let last = drawn.last().expect("a drawing");
        (drawn.len(), last.forms.len(), last.labels.len())
    };
    assert_eq!(count(&mut fake), (3, 2, 2));
    // They stay over a new reading.
    let more = go(&mut session, &mut fake, "box #5");
    assert_eq!(more.stopped, None);
    assert_eq!(count(&mut fake), (4, 3, 2));
    let cleared = go(&mut session, &mut fake, "clear\nclear");
    assert_eq!((cleared.done, cleared.stopped), (2, None));
    assert_eq!(count(&mut fake), (5, 0, 0));
    assert!(fake.received().is_empty());
}

#[test]
fn a_question_may_be_asked_and_a_text_waited_for() {
    let (mut session, mut fake) = guide();
    fake.answer(Answer::Yes);
    let ran = go(
        &mut session,
        &mut fake,
        "wait \"Send\"\nconfirm \"Did it work?\"",
    );
    assert_eq!((ran.done, ran.stopped), (2, None));
    assert_eq!(fake.asked().len(), 1);
}

#[test]
fn nothing_is_drawn_where_the_element_does_not_show() {
    let (mut session, mut fake) = guide();
    fake.set_covers(&[window().bounds]);
    let covered = go(&mut session, &mut fake, "circle #2");
    assert_eq!(stop_code(&covered), Some(ErrorCode::Refused));
    fake.set_covers(&[]);
    let unknown = go(&mut session, &mut fake, "circle #99");
    assert_eq!(stop_code(&unknown), Some(ErrorCode::InvalidCommand));
    assert!(fake.person().drawn().is_empty());
}

#[test]
fn the_modes_that_act_draw_nothing_and_a_dry_run_only_checks() {
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        for line in ["circle #2", "circle \"Send\"", "clear"] {
            let (_, mut fake) = guide();
            let ran = go(&mut session(mode), &mut fake, line);
            assert_eq!(stop_code(&ran), Some(ErrorCode::Refused), "{mode:?} {line}");
            assert!(fake.person().drawn().is_empty());
        }
    }
    let (_, mut fake) = guide();
    let ran = go(&mut session(Mode::DryRun), &mut fake, "circle #2\nclear");
    assert_eq!((ran.done, ran.stopped), (2, None));
    assert!(fake.person().drawn().is_empty());
}

#[test]
fn a_stop_takes_the_shapes_away() {
    let (mut session, mut fake) = guide();
    let ran = go(&mut session, &mut fake, "circle #2");
    assert_eq!(ran.stopped, None);
    let now = std::time::Instant::now();
    fake.press(&[now, now]);
    let stopped = session
        .may_act(&mut fake)
        .expect_err("the person stopped it");
    assert_eq!(stopped.code, ErrorCode::Refused);
    let last = fake.person().drawn().last().expect("a drawing");
    assert!(last.is_empty());
}

#[test]
fn guide_mode_is_for_the_persons_desktop() {
    let own = session(Mode::Guide).on_desktop(Desktop::Own);
    assert_eq!(
        own.err().map(|error| error.code),
        Some(ErrorCode::InvalidArgs)
    );
    assert_eq!(
        Desktop::of_run(None, Desktop::Own, Mode::Guide),
        Ok(Desktop::Person)
    );
    assert!(Desktop::set_aside(None, Desktop::Own, Mode::Guide).is_some());
}
