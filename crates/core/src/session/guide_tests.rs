//! Guide mode acts on nothing, whatever the line, and draws only where the
//! element shows.

use super::fixtures::{batch, fake, session, stop_code, window};
use super::{BatchResult, Session};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::Answer;
use crate::platform::fake::FakePlatform;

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
        assert!(fake.received().is_empty(), "{line}");
        assert!(
            fake.asked().is_empty() && fake.opened().is_empty(),
            "{line}"
        );
        assert!(fake.uploaded().is_empty() && fake.closed().is_empty());
        assert!(fake.window_changes().is_empty(), "{line}");
        assert!(fake.person().drawn().is_empty(), "{line}");
    }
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
