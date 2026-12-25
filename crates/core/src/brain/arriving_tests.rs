//! The lines of a reply run as they arrive: when each runs, what a reply that
//! is cut off runs, and that nothing else is judged otherwise than in a reply
//! that is read whole.

use std::time::Duration;

use super::fixtures::{Ran, TASK, fake, handle, run_in, tree, unbound, window};
use super::model::{Model, ModelError, Turn};
use super::step::{End, Took};
use crate::config::{Limits, Run};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, OpenTarget, WindowHandle};
use crate::session::Screen;

/// A model that writes each reply in parts, each of which is followed by a
/// look at the stop, and ends it as it is told.
struct Writes {
    /// The parts of each reply, and why it broke off, if it did.
    replies: Vec<(Vec<&'static str>, Option<ModelError>)>,
    /// How many parts of each reply were wanted, and what each turn told of
    /// the last one. A reply that was asked for whole has no entry in `wanted`.
    wanted: Vec<usize>,
    answers: Vec<String>,
}

impl Writes {
    fn new(replies: Vec<(Vec<&'static str>, Option<ModelError>)>) -> Self {
        Self {
            replies: replies.into_iter().rev().collect(),
            wanted: Vec::new(),
            answers: Vec::new(),
        }
    }

    fn next(&mut self, turn: &Turn<'_>) -> (Vec<&'static str>, Option<ModelError>) {
        assert_eq!(turn.task, TASK);
        self.answers.push(turn.answer.to_owned());
        let over = || (vec!["fail \"no more replies\""], None);
        self.replies.pop().unwrap_or_else(over)
    }
}

impl Model for Writes {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        _: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let (parts, broke) = self.next(turn);
        broke.map_or_else(|| Ok(parts.concat()), Err)
    }

    fn reply_in_parts(
        &mut self,
        turn: &Turn<'_>,
        heard: &mut dyn FnMut(Option<&str>) -> bool,
    ) -> Result<String, ModelError> {
        let (parts, broke) = self.next(turn);
        for (at, part) in (1..).zip(&parts) {
            if heard(Some(part)) {
                self.wanted.push(at);
                return Err(ModelError::Final("it was given up".to_owned()));
            }
        }
        self.wanted.push(parts.len());
        broke.map_or_else(|| Ok(parts.concat()), Err)
    }
}

fn work(mode: Mode, arrive: bool, model: &mut Writes) -> (Ran, FakePlatform) {
    let mut fake = fake();
    fake.set_installed(&["Mail"]);
    let limits = Limits::default();
    let mut session = unbound(mode, limits.clone(), &fake);
    let bounds = Run {
        lines_as_they_arrive: arrive,
        ..Run::default()
    };
    session.bind_to(&window()).expect("the window is there");
    let ran = run_in(&mut session, &mut fake, model, &bounds, &limits);
    (ran, fake)
}

/// The same on the agent's own desktop, where a line opens an app.
fn work_there(model: &mut Writes) -> (Ran, FakePlatform) {
    let mut fake = fake();
    fake.set_installed(&["Mail"]);
    let mut new = window();
    new.handle = WindowHandle(8);
    fake.brings("Mail", Duration::from_millis(20), new, tree("Ana"));
    let limits = Limits::default();
    let mut session = unbound(Mode::Background, limits.clone(), &fake)
        .on_desktop(Desktop::Own)
        .expect("background mode has a desktop of its own");
    let bounds = Run {
        lines_as_they_arrive: true,
        ..Run::default()
    };
    session.bind_to(&window()).expect("the window is there");
    let ran = run_in(&mut session, &mut fake, model, &bounds, &limits);
    (ran, fake)
}

fn press(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Press)
}

/// What the first step's lines came to: how many ran, what stopped them and at
/// which line, and how many were dropped.
fn came_to(ran: &Ran) -> (usize, Option<(usize, ErrorCode)>, usize) {
    let Took::Lines {
        answer: Ok(answer), ..
    } = &ran.steps[0].took
    else {
        panic!("{:?}", ran.steps[0].took);
    };
    let stop = answer.stopped.as_ref();
    let stop = stop.map(|stop| (stop.line, stop.error.code));
    (answer.done, stop, answer.dropped)
}

#[test]
fn a_line_runs_once_its_line_break_came_and_a_bad_one_ends_the_reply_there() {
    // The third part completes the second line, which names nothing, so the
    // fourth is not waited for: both lines ran while the reply was written.
    let parts = vec!["cli", "ck #2\nclick #9", "9\n", "click #2\n"];
    let mut model = Writes::new(vec![(parts, None)]);
    let (ran, fake) = work(Mode::Background, true, &mut model);
    assert_eq!(model.wanted[0], 3);
    assert_eq!(fake.received(), [press(2)]);
    assert_eq!(came_to(&ran), (1, Some((2, ErrorCode::InvalidCommand)), 0));
    assert_eq!(ran.steps[0].said, "click #2\nclick #99\n");
    assert!(model.answers[1].starts_with("1 of your 2 lines ran; line 2 stopped the rest"));
}

#[test]
fn the_line_a_reply_was_cut_in_never_runs() {
    // `click #2` could be the start of `click #21`.
    let busy = || ModelError::Transient("the answer broke off".to_owned());
    let cut = |parts| {
        let mut model = Writes::new(vec![(parts, Some(busy()))]);
        let (ran, fake) = work(Mode::Background, true, &mut model);
        (ran, fake, model)
    };
    let (ran, fake, model) = cut(vec!["set #4 \"Sam\"\n", "click #2"]);
    let set = Received::Action(handle(4), ElementAction::SetValue("Sam".to_owned()));
    assert_eq!(fake.received(), [set]);
    assert_eq!(came_to(&ran), (1, Some((2, ErrorCode::Io)), 0));
    // What ran is not asked for again: the next turn says how far it came.
    assert_eq!(ran.steps.len(), 2);
    assert!(model.answers[1].contains("your reply broke off here"));
    // One that was cut before a line ran is asked for again as ever.
    let (ran, fake, model) = cut(vec!["Now ", "click #2"]);
    assert!(fake.received().is_empty());
    assert_eq!((ran.steps.len(), model.answers.len()), (1, 2));
    assert_eq!(model.answers, ["", ""]);
    // Its end is told apart from a reply that is whole without a line break.
    let mut whole = Writes::new(vec![(vec!["wait 1\n", "click #2"], None)]);
    let (ran, fake) = work(Mode::Background, true, &mut whole);
    assert_eq!(fake.received(), [press(2)]);
    assert_eq!(came_to(&ran), (2, None, 0));
}

#[test]
fn a_reply_that_was_cut_for_good_ends_the_run_after_the_step_is_told() {
    let long = ModelError::Final("the reply was cut off".to_owned());
    let mut model = Writes::new(vec![(vec!["click #2\nclick #3"], Some(long.clone()))]);
    let (ran, fake) = work(Mode::Background, true, &mut model);
    assert_eq!(ran.end, End::Model(long));
    assert_eq!(ran.steps.len(), 1);
    assert_eq!(fake.received(), [press(2)]);
}

/// A reply that a line stops is the one difference: what the model wrote after
/// that line is not read, so nobody counts it.
#[test]
fn a_reply_comes_to_the_same_whether_it_is_read_whole_or_as_it_arrives() {
    for reply in [
        "click #2",
        "click #2\nset #4 \"Sam\"\n",
        "\nclick #2\r\n\nwait 1\r\n",
        "Saving it.\n```\nclick #2\nset #4 \"Sam\"\n```\nThat saves it.",
        "note \"the draft\"\nclick #2",
        "First I save.\nclick #2\nset #4 \"Sam\"",
        "click #2\nclick #3",
        "done \"saved\"",
        "fail \"no\"",
        "I do not know.",
        "clik #2\nclick #2",
        "click #2 and\nmore talk",
        "```\n```",
        "```\nclick",
        "```\nclick #2\nclick #77\n```",
        "open \"Mail\"\nwait 1\nclick button \"Save draft\"",
        "open \"Mail\"\nclick #2",
        "open \"Mail\"\nbad line",
        "click #2\nhold shift\nclick #2\nrelease shift\nclick #2",
        "hold mouse button \"Save draft\"\nmove #4\nrelease mouse",
        "click #2\nclipboard get\nset #4 \"Sam\"",
        "",
    ] {
        for mode in [Mode::DryRun, Mode::Background] {
            // One character at a time.
            let parts: Vec<&str> = reply.split_inclusive(|_| true).collect();
            let mut arrives = Writes::new(vec![(parts, None)]);
            let mut whole = Writes::new(vec![(vec![reply], None)]);
            let (one, on) = work(mode, true, &mut arrives);
            let (other, off) = work(mode, false, &mut whole);
            assert!(!arrives.wanted.is_empty() && whole.wanted.is_empty());
            assert_eq!(on.received(), off.received(), "{reply:?}");
            assert_eq!(on.opened(), off.opened(), "{reply:?}");
            assert_eq!(one.end, other.end, "{reply:?}");
            let took = |ran: &Ran| -> Vec<Took> {
                ran.steps.iter().map(|step| step.took.clone()).collect()
            };
            assert_eq!(took(&one), took(&other), "{reply:?} in {mode:?}");
            assert_eq!(arrives.answers, whole.answers, "{reply:?}");
        }
    }
}

#[test]
fn what_breaks_the_format_further_down_stops_the_reply_there() {
    for (reply, why) in [
        ("click #2\nclik #3\n", "`clik #3` is no command line"),
        ("click #2\ndone \"saved\"", "stand alone"),
        ("click #2\n```\nclick #3\n```", "it holds ```"),
        ("```\nclick #2\n", "never closes it"),
        ("```\nclick #2\n```\n```\nclick #3\n```", "one fenced block"),
    ] {
        let mut model = Writes::new(vec![(vec![reply], None)]);
        let (ran, fake) = work(Mode::Background, true, &mut model);
        assert_eq!(fake.received(), [press(2)], "{reply:?}");
        let stop = Some((2, ErrorCode::InvalidCommand));
        assert_eq!(came_to(&ran), (1, stop, 0), "{reply:?}");
        assert!(model.answers[1].contains(why), "{}", model.answers[1]);
    }
}

#[test]
fn lines_after_an_open_wait_for_the_end_and_run_together() {
    let parts = vec!["click #2\n", "open \"Mail\"\n", "wait \"Send\"\n", "wait 1"];
    let mut model = Writes::new(vec![(parts, None)]);
    let (ran, fake) = work_there(&mut model);
    assert_eq!(came_to(&ran), (4, None, 0));
    assert_eq!(fake.opened(), [OpenTarget::App("Mail".to_owned())]);
    // Cut off, none of them runs, though their line breaks came.
    let late = ModelError::Transient("too late".to_owned());
    let parts = vec!["click #2\n", "open \"Mail\"\n", "wait \"Send\"\n"];
    let mut model = Writes::new(vec![(parts, Some(late))]);
    let (ran, fake) = work_there(&mut model);
    assert_eq!(came_to(&ran), (1, Some((2, ErrorCode::Io)), 1));
    assert!(fake.opened().is_empty());
}

#[test]
fn the_look_for_a_change_is_taken_once_after_the_last_line() {
    let mut model = Writes::new(vec![(vec!["click #2\n", "click #2\n", "wait 1\n"], None)]);
    let (ran, _) = work(Mode::Background, true, &mut model);
    let Took::Lines {
        answer: Ok(answer), ..
    } = &ran.steps[0].took
    else {
        panic!("{:?}", ran.steps[0].took);
    };
    assert!(matches!(answer.screen, Screen::Unchanged { .. }));
    assert!(ran.steps[0].timing.response.is_some());
}

#[test]
fn a_risky_line_waits_for_the_person_and_no_other_line_follows_it() {
    // Nobody answers, so `Send` is not pressed and nothing after it is.
    let mut model = Writes::new(vec![(vec!["click #3\n", "click #2\n"], None)]);
    let (ran, fake) = work(Mode::Background, true, &mut model);
    assert!(matches!(ran.end, End::NeedsConfirm(_)), "{:?}", ran.end);
    assert_eq!(model.wanted, [1]);
    assert!(fake.received().is_empty());
}

#[test]
fn a_session_that_uses_the_persons_mouse_reads_its_replies_whole() {
    for mode in [Mode::Drive, Mode::Auto] {
        let mut model = Writes::new(vec![(vec!["wait 1\n", "bad"], None)]);
        let (ran, _) = work(mode, true, &mut model);
        assert!(model.wanted.is_empty());
        assert!(matches!(ran.steps[0].took, Took::Nothing(_)));
    }
}
