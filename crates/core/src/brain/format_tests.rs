//! A reply that breaks the format runs nothing, and the model is told the
//! rule it broke.

use super::fixtures::{Told, fake, run_with};
use super::task::{End, Took};
use crate::modes::Mode;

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
