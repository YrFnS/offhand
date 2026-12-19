//! A reply that breaks the format runs nothing, and the model is told the
//! rule it broke.

use std::time::Duration;

use super::fixtures::{Told, fake, handle, rules, run_in, run_with, tree, window};
use super::task::{End, Took};
use crate::config::{Actions, Limits, Run};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::Posted;
use crate::session::Session;

/// What the model was told after its first reply.
fn told_first(model: &Told) -> &str {
    &model.shown[1].0
}

#[test]
fn an_example_block_beside_the_real_one_presses_no_button() {
    let mut fake = fake();
    // Today's two blocks would have pressed Send and then Save draft.
    let reply = "For example:\n```\nclick #3\n```\nSo I do:\n```\nclick #2\n```";
    let mut model = Told::new(&[reply, "fail \"no\""]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert!(fake.received().is_empty() && fake.asked().is_empty());
    assert!(matches!(ran.steps[0].took, Took::Nothing(_)));
    assert!(
        told_first(&model)
            .starts_with("none of your reply ran: it holds more than one fenced block"),
        "{}",
        told_first(&model)
    );
    assert_eq!(ran.end, End::Failed("no".to_owned()));
}

#[test]
fn a_fence_left_open_or_a_mark_inside_a_line_is_told_by_its_rule() {
    for (reply, rule) in [
        ("```\nclick #2", "it opens a code fence and never closes it"),
        (
            "  ```\nclick #2\n  ```",
            "it holds ``` somewhere other than at the start",
        ),
        (
            "Do this: ```click #2```",
            "it holds ``` somewhere other than at the start",
        ),
    ] {
        let mut fake = fake();
        let mut model = Told::new(&[reply, "fail \"no\""]);
        run_with(Mode::Background, &mut fake, &mut model);
        assert!(fake.received().is_empty(), "{reply}");
        let told = told_first(&model);
        assert!(
            told.starts_with(&format!("none of your reply ran: {rule}")),
            "{told}"
        );
    }
}

#[test]
fn done_with_no_words_is_not_taken_and_the_form_is_told() {
    let mut fake = fake();
    let mut model = Told::new(&["done \"\"", "done", "done \" \"", "done \"saved\""]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    // Asked again twice, as `run.ask_again` says: the third ends the run,
    // and no `done` was taken.
    assert_eq!((ran.end, model.asked()), (End::NoCommand, 3));
    assert!(
        ran.steps
            .iter()
            .all(|step| matches!(step.took, Took::Nothing(_)))
    );
    let told = told_first(&model);
    assert!(
        told.starts_with(
            "none of your reply ran: `done \"\"` is not taken: `done` is written \
                          `done \"what was done\"`"
        ),
        "{told}"
    );
}

#[test]
fn a_malformed_fail_is_told_its_form_and_ends_nothing() {
    let mut fake = fake();
    let mut model = Told::new(&["fail it cannot be done", "fail \"no Save button\""]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert!(told_first(&model).contains("`fail` is written `fail \"why\"`"));
    assert_eq!(ran.end, End::Failed("no Save button".to_owned()));
    assert_eq!(model.asked(), 2);
}

/// The sentence that only a run on the agent's own desktop is shown.
const SHARE: &str = "Put `focus #7` and `type \"text\"` in one reply";

#[test]
fn on_the_persons_desktop_nothing_is_said_of_focus_and_type_sharing_a_reply() {
    let mut fake = fake();
    let mut model = Told::new(&["fail \"no\""]);
    run_with(Mode::Background, &mut fake, &mut model);
    assert!(!model.instructions[0].contains(SHARE));
    assert!(!model.instructions[0].contains("desktop of its own"));
}

#[test]
fn on_the_agents_own_desktop_focus_and_type_share_a_reply_as_the_model_is_told() {
    let mut fake = fake();
    fake.set_shown(true);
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
    let mut model = Told::new(&[
        "focus #4\ntype \"sam\"",
        "focus #4",
        "type \"ana\"",
        "fail \"typed once\"",
    ]);
    let ran = run_in(
        &mut session,
        &mut fake,
        &mut model,
        &Run::default(),
        &limits,
    );

    // Every turn told the model the rule.
    assert_eq!(model.instructions.len(), 4);
    assert!(model.instructions.iter().all(|told| told.contains(SHARE)));
    // The text typed in the reply of its `focus` was posted to the field;
    // the one typed a reply later was refused.
    let posted: Vec<_> = fake.posted().iter().map(|(_, what)| what.clone()).collect();
    let sam = Posted::Text {
        to: handle(4),
        text: "sam".to_owned(),
    };
    assert_eq!(posted, [sam]);
    assert_eq!(ran.codes(), [None, None, Some(ErrorCode::Refused), None]);
    assert_eq!(ran.end, End::Failed("typed once".to_owned()));
}

#[test]
fn a_done_that_is_taken_starts_the_count_of_asking_again_anew() {
    let mut fake = fake();
    // Each reply takes 10 ms, and the window changes while the model
    // writes its third: the `done` in it does not hold, and is taken.
    fake.set_window_after(Duration::from_millis(25), window(), tree("late"));
    let replies = ["hm", "hm", "done \"early\"", "hm", "hm", "done \"saved\""];
    let mut model = Told::new(&replies).thinking(fake.sleeper(), Duration::from_millis(10));
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    // Two replies were asked again before the `done` and two after it:
    // without the new count, the second after it would end the run.
    assert_eq!(ran.end, End::Done("saved".to_owned()));
    assert_eq!(model.asked(), 6);
}
