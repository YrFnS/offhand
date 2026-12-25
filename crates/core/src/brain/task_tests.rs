//! The loop on a scripted desktop: how a task goes on, and what ends it.

use std::time::Duration;

use super::fixtures::{Told, WINDOW, fake, handle, rules, run_in, run_with, tree, unbound, window};
use super::model::ModelError;
use super::script::Scripted;
use super::step::{Check, End, Step, Took};
use super::task::{Task, run};
use crate::config::{Actions, Limits, Run};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, OpenTarget, Platform, Window};
use crate::session::Session;

fn press(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Press)
}

fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// The settings with `max_steps` replies at most.
fn steps(max_steps: usize) -> Run {
    Run {
        max_steps,
        ..Run::default()
    }
}

#[test]
fn a_task_is_done_in_several_steps() {
    let mut fake = fake();
    // The field shows the address once the session has waited 100 ms.
    fake.set_window_after(millis(100), window(), tree("sam@example.com"));
    let mut model = Told::new(&[
        "I fill in the address first.\nset #4 \"sam@example.com\"\nwait 100",
        "```\nclick #2\n```",
        "done \"the draft to Sam is saved\"",
    ]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    assert_eq!(ran.end, End::Done("the draft to Sam is saved".to_owned()));
    let set = ElementAction::SetValue("sam@example.com".to_owned());
    assert_eq!(
        fake.received(),
        [Received::Action(handle(4), set), press(2)]
    );
    // Each turn showed what the last lines answered and the window as it
    // read then.
    let (answers, screens): (Vec<_>, Vec<_>) = model.shown.iter().cloned().unzip();
    assert_eq!(
        answers,
        [
            "",
            "2 of your 2 lines ran",
            "1 of your 1 lines ran; the window below is shown as it was before these lines, so \
             nothing they did shows in it"
        ]
    );
    assert_eq!(
        screens[0],
        "#1 window \"Mail\"\n #2 button \"Save draft\" click\n #3 button \"Send\" click\n \
         #4 field \"To\"=\"\" focused set focus\n"
    );
    assert!(screens[1].contains("\"To\"=\"sam@example.com\""));
    assert_eq!(screens[1], screens[2]);
    // And each reply was told, with what became of it.
    assert_eq!(ran.steps.len(), 3);
    assert_eq!(ran.steps[1].said, "```\nclick #2\n```");
    let done = Took::Done {
        reason: "the draft to Sam is saved".to_owned(),
        check: Check::Same,
    };
    assert_eq!(ran.steps[2].took, done);
}

#[test]
fn a_reply_with_no_command_is_asked_again_and_then_given_up_on() {
    let mut fake = fake();
    let mut model = Told::new(&[
        "I think I should press Save.",
        "Click #2",
        "sorry",
        "click #2",
    ]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    // Asked again twice, as `run.ask_again` says; the third ends the task.
    assert_eq!(ran.end, End::NoCommand);
    assert_eq!(model.asked(), 3);
    assert!(fake.received().is_empty());
    let why = Took::Nothing("it holds no command line".to_owned());
    assert!(ran.steps.iter().all(|step| step.took == why));
    assert!(
        model.shown[1]
            .0
            .starts_with("none of your reply ran: it holds no command line. Reply with command"),
        "{}",
        model.shown[1].0
    );
}

#[test]
fn a_reply_that_is_taken_starts_the_count_again() {
    let mut fake = fake();
    let replies = ["hm", "hm", "click #2", "hm", "hm", "done \"saved\""];
    let mut model = Told::new(&replies);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert_eq!(ran.end, End::Done("saved".to_owned()));
    assert_eq!(fake.received(), [press(2)]);

    // With `ask_again` at 0 the first such reply ends the task.
    let never = Run {
        ask_again: 0,
        ..Run::default()
    };
    let (limits, mut model) = (Limits::default(), Told::new(&replies));
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let ran = run_in(&mut session, &mut fake, &mut model, &never, &limits);
    assert_eq!((ran.end, model.asked()), (End::NoCommand, 1));
}

#[test]
fn a_reply_that_mixes_lines_the_grammar_takes_with_others_runs_none() {
    let mut fake = fake();
    let mut model = Told::new(&[
        "click #2\nthen the Send one\nclick #3",
        "```\nclick #2\nclik #3\n```",
        "done \"gave up\"",
    ]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    assert!(fake.received().is_empty() && fake.asked().is_empty());
    let whys: Vec<&Took> = ran.steps.iter().map(|step| &step.took).collect();
    let no = |why: &str| Took::Nothing(why.to_owned());
    assert_eq!(
        whys[..2],
        [
            &no("`then the Send one` is no command line: unknown command `then`"),
            &no("`clik #3` is no command line: unknown command `clik`"),
        ]
    );
    assert!(
        model.shown[1]
            .0
            .contains("`then the Send one` is no command line")
    );
    assert_eq!(ran.end, End::Done("gave up".to_owned()));
}

#[test]
fn done_is_held_against_a_fresh_look() {
    let mut fake = fake();
    // The window changes while the model writes its first reply.
    fake.set_window_after(millis(10), window(), tree("late"));
    let mut model = Told::new(&[
        "done \"nothing to do\"",
        "set #4 \"sam\"",
        "done \"now it is\"",
    ])
    .thinking(fake.sleeper(), millis(10));
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    // The first `done` was said of a window that read otherwise on the
    // look after it: the task went on, and the model was shown that window
    // and told so.
    let claim = |reason: &str, check| Took::Done {
        reason: reason.to_owned(),
        check,
    };
    assert_eq!(ran.steps[0].took, claim("nothing to do", Check::Changed));
    assert!(
        model.shown[1].0.starts_with(
            "you said the task is done (nothing to do), and since then the text of #4 changed"
        ),
        "{}",
        model.shown[1].0
    );
    assert!(model.shown[1].1.contains("\"To\"=\"late\""));
    // The second was said of the window as the look after it found it.
    assert_eq!(ran.steps[2].took, claim("now it is", Check::Same));
    assert_eq!(ran.end, End::Done("now it is".to_owned()));
    assert_eq!(model.asked(), 3);
}

#[test]
fn the_most_steps_end_a_task_that_goes_on() {
    let mut fake = fake();
    let mut model = Told::new(&["wait 1", "wait 2", "wait 3", "wait 4", "wait 5", "wait 6"]);
    let (limits, bounds) = (Limits::default(), steps(5));
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let ran = run_in(&mut session, &mut fake, &mut model, &bounds, &limits);
    // Five replies, each with a new line that ran: progress, and still the
    // end.
    assert_eq!(
        (ran.end, model.asked(), ran.steps.len()),
        (End::Steps, 5, 5)
    );

    // A `done` in the last reply allowed is still held against its look.
    let mut model = Told::new(&["wait 1", "done \"waited\"", "wait 1"]);
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let ran = run_in(&mut session, &mut fake, &mut model, &steps(2), &limits);
    assert_eq!(ran.end, End::Done("waited".to_owned()));
}

#[test]
fn three_turns_without_progress_end_a_task() {
    // No line runs, and the window reads the same: `#9` is in no snapshot.
    let mut fake = fake();
    let mut model = Told::new(&["click #9"; 9]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert_eq!(ran.codes(), [Some(ErrorCode::InvalidCommand); 3]);
    assert_eq!((ran.end, model.asked()), (End::NoProgress, 3));
    assert_eq!(
        model.shown[1].0,
        "0 of your 1 lines ran; line 1 stopped the rest: invalid_command: the snapshot has no \
         element #9"
    );
}

#[test]
fn a_window_that_reads_otherwise_is_progress_though_no_line_ran() {
    let mut fake = fake();
    // The window changes during the first two replies, and then no more.
    fake.set_window_after(millis(10), window(), tree("a"));
    fake.set_window_after(millis(20), window(), tree("ab"));
    let mut model = Told::new(&["click #9"; 9]).thinking(fake.sleeper(), millis(10));
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert_eq!((ran.end, model.asked()), (End::NoProgress, 5));
}

#[test]
fn a_script_that_runs_out_ends_the_task_and_says_so() {
    let mut fake = fake();
    let mut model = Scripted::from_text("click #2\n---\nwait 1\n");
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    let said = "the script ran out: it held 2 replies, and the task was not ended by then";
    assert_eq!(ran.end, End::Model(ModelError::Final(said.to_owned())));
    assert_eq!((ran.steps.len(), fake.received()), (2, &[press(2)][..]));
}

#[test]
fn fail_ends_a_task_at_once_with_its_reason() {
    let mut fake = fake();
    let mut model = Told::new(&["fail \"the draft has no Save button\"", "click #2"]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    let reason = "the draft has no Save button".to_owned();
    assert_eq!(ran.end, End::Failed(reason.clone()));
    assert_eq!(ran.steps[0].took, Took::Fail(reason));
    assert_eq!(model.asked(), 1);
}

#[test]
fn a_dry_run_judges_every_line_and_does_nothing() {
    let mut fake = fake();
    let mut model = Told::new(&["set #4 \"sam\"\nclick #2", "click #2", "done \"judged\""]);
    let ran = run_with(Mode::DryRun, &mut fake, &mut model);
    // The lines passed, which is progress there; nothing was done, nobody
    // was asked and no key was watched, and the window read the same, so
    // `done` held at once.
    assert_eq!(ran.end, End::Done("judged".to_owned()));
    assert!(fake.received().is_empty() && fake.asked().is_empty() && fake.watched().is_empty());
    assert_eq!(
        model.shown[1].0,
        "this is a dry run: 2 of your 2 lines passed every check, nothing was done, and the \
         window is as it was"
    );
    assert_eq!(model.shown[0].1, model.shown[2].1);

    // Lines that pass keep a dry run going to the last step allowed.
    let (limits, mut model) = (Limits::default(), Told::new(&["click #2"; 9]));
    let mut session = unbound(Mode::DryRun, limits.clone(), &fake);
    let ran = run_in(&mut session, &mut fake, &mut model, &steps(4), &limits);
    assert_eq!((ran.end, model.asked()), (End::Steps, 4));

    // It ends where a real run would ask the person, and asks nobody.
    let mut model = Told::new(&["click #2\nclick #3", "click #3"]);
    let ran = run_with(Mode::DryRun, &mut fake, &mut model);
    let asked = "\"Send\" matches the risk word `send`".to_owned();
    assert_eq!(ran.end, End::NeedsConfirm(asked));
    assert!(fake.asked().is_empty() && model.asked() == 1);
}

#[test]
fn a_key_into_a_password_field_ends_the_run_needs_confirm() {
    let mut fake = FakePlatform::new();
    let mut root = tree("");
    root.children[2].state.password = true;
    fake.set_window(window(), root);
    let mut model = Told::new(&["key a", "key a"]);
    let ran = run_with(Mode::Drive, &mut fake, &mut model);
    let End::NeedsConfirm(asked) = &ran.end else {
        panic!("{:?}", ran.end)
    };
    assert!(asked.contains("types into a password field"), "{asked}");
    assert!(fake.received().is_empty());
}

/// A background session on the agent's own desktop, which starts empty.
fn on_own_desktop(fake: &FakePlatform) -> Session {
    Session::unbound(
        Mode::Background,
        rules(),
        Limits::default(),
        Actions::default(),
    )
    .with_pause(fake.sleeper())
    .on_desktop(Desktop::Own)
    .expect("background mode takes the agent's own desktop")
}

#[test]
fn a_session_with_no_window_takes_the_one_its_open_line_brings() {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail"]);
    // The app shows its window 100 ms after it was opened.
    fake.set_window_after(millis(100), window(), tree(""));
    let mut session = on_own_desktop(&fake);
    let mut model = Told::new(&["open \"Mail\"\nwait 100", "click #2", "done \"saved\""]);
    let task = Task {
        words: super::fixtures::TASK,
        run: &Run::default(),
        limits: &Limits::default(),
        app: None,
        pictures: None,
        plain: true,
        typed: &|| None,
    };
    let mut steps: Vec<Step> = Vec::new();
    // As the command does: the one window that desktop has.
    let mut only = |_: &dyn Platform, windows: Vec<Window>| match windows.as_slice() {
        [only] => Ok(only.clone()),
        _ => Err(Error::new(ErrorCode::StaleRef, "no window yet")),
    };
    let told = &mut |step| steps.push(step);
    let end = run(&task, &mut session, &mut fake, &mut model, &mut only, told).end;

    assert_eq!(end, End::Done("saved".to_owned()));
    assert_eq!(fake.opened(), [OpenTarget::App("Mail".to_owned())]);
    assert_eq!(fake.received(), [press(2)]);
    // Before the window was there the model was told that none is read.
    assert_eq!(
        model.shown[0].1,
        "the window cannot be read: stale_ref: no window yet\n"
    );
    assert!(model.shown[1].1.starts_with("#1 window \"Mail\"\n"));
    assert!(session.bound());
    // The session keeps the window it took.
    assert!(session.bind(WINDOW).is_err());
}

#[test]
fn a_reply_opens_an_app_and_names_what_is_in_its_window() {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail"]);
    fake.brings("Mail", millis(100), window(), tree(""));
    let lines = "open \"Mail\"\nset \"To\" \"sam\"\nclick \"Save draft\"";
    let mut model = Told::new(&[lines, "done \"saved\""]);
    let limits = Limits::default();
    let session = unbound(Mode::Background, limits.clone(), &fake);
    let mut session = session.on_desktop(Desktop::Own).unwrap();
    let ran = run_in(&mut session, &mut fake, &mut model, &steps(2), &limits);
    assert_eq!(ran.codes(), [None, None]);
    let set = ElementAction::SetValue("sam".to_owned());
    let wanted = [Received::Action(handle(4), set), press(2)];
    assert_eq!(fake.received(), wanted);
}

#[test]
fn a_model_that_was_shown_its_window_after_an_open_may_name_what_is_in_it() {
    // The app it opened shows none, and each turn shows the window it has.
    let mut fake = fake();
    fake.set_installed(&["Paint"]);
    let mut model = Told::new(&["open \"Paint\"", "click \"Save draft\"", "done \"saved\""]);
    let limits = Limits::default();
    let session = unbound(Mode::Background, limits.clone(), &fake);
    let mut session = session.on_desktop(Desktop::Own).unwrap();
    session.bind(WINDOW).unwrap();
    let ran = run_in(&mut session, &mut fake, &mut model, &steps(3), &limits);
    assert_eq!(ran.codes(), [None, None, None]);
    assert_eq!(fake.received(), [press(2)]);
}
