//! The text of a run shows what the model and the screen said on its own
//! line, escaped and cut; `--json` keeps the whole text.

use offhand_core::brain::{Check, End, Step, Timing, Took};
use offhand_core::config::Run;
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;

use super::Outcome;
use super::config_tests::run_with;
use crate::step_log;
use crate::test_desktop::{desktop, is_clean};

/// More characters than any line of the text shows, behind characters
/// that take no room or turn the line round.
pub(super) fn hidden_and_long() -> String {
    format!("\u{200b}\u{202e}\u{2066}{}", "x".repeat(1_000_009))
}

/// The longest line of `text`, in characters.
fn longest(text: &str) -> usize {
    text.lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
}

#[test]
fn every_text_from_the_model_is_escaped_and_cut() {
    let long = hidden_and_long();
    let script = format!("click #7\nnope\u{200b}\n---\nset #4 \"{long}\"\n---\nfail \"{long}\"\n");
    let mut platform = desktop();
    let ran = run_with("print-fail", "", &script, &[], &mut platform);
    let text = ran.to_text();
    // The first line; two for the first step, five for the second, whose
    // line the session refused, and two for the last; and the end.
    assert!(is_clean(&text, 11), "{text:.2000}");
    assert!(longest(&text) < 2_500, "{}", longest(&text));
    assert!(
        text.contains("  nothing ran: `nope\\u{200b}` is no command line"),
        "{text:.2000}"
    );
    assert!(
        text.contains("  set #4 \"\\u{200b}\\u{202e}\\u{2066}xxx"),
        "{text:.2000}"
    );
    assert!(
        text.contains("  fail: \\u{200b}\\u{202e}\\u{2066}xxx"),
        "{text:.2000}"
    );
    assert!(
        text.contains("cannot be done: \\u{200b}\\u{202e}\\u{2066}xxx"),
        "{text:.2000}"
    );
    // The JSON holds every character the model sent.
    let data = ran.to_json();
    assert_eq!(data["steps"][2]["reason"].as_str(), Some(long.as_str()));
    let message = data["end"]["message"].as_str().unwrap_or_default();
    assert!(message.chars().count() > 1_000_009);
}

#[test]
fn a_done_and_its_end_are_escaped_and_cut() {
    let long = hidden_and_long();
    let script = format!("done \"{long}\"\n");
    let mut platform = desktop();
    let ran = run_with("print-done", "", &script, &[], &mut platform);
    assert!(ran.done());
    let text = ran.to_text();
    // The first line, three for the step, and the end.
    assert!(is_clean(&text, 5), "{text:.2000}");
    assert!(longest(&text) < 2_500);
    assert!(
        text.contains("  done: \\u{200b}\\u{202e}\\u{2066}xxx"),
        "{text:.2000}"
    );
    assert!(text.contains("done in 1 step: \\u{200b}"), "{text:.2000}");
    assert_eq!(
        ran.to_json()["steps"][0]["reason"].as_str(),
        Some(long.as_str())
    );
}

#[test]
fn every_finding_of_the_look_after_a_done_has_its_word_and_only_two_agree() {
    for (check, word, agreed) in [
        (Check::Same, "same", true),
        (Check::Ticking, "ticking", true),
        (Check::Changed, "changed", false),
        (Check::Unread, "unread", false),
    ] {
        let step = Step {
            said: "done \"saved\"".to_owned(),
            took: Took::Done {
                reason: "saved".to_owned(),
                check,
            },
            plain: false,
            pictured: false,
            timing: Timing::default(),
        };
        // The timing log knows the same word, and reads it back.
        let record = step_log::step("1-1", 1, &step);
        assert_eq!(record["check"], word);
        assert!(step_log::read::CHECKS.contains(&word));
        let ran = Outcome {
            mode: Mode::Background,
            desktop: Desktop::Person,
            aside: None,
            task: "save".to_owned(),
            steps: vec![step],
            new_tasks: Vec::new(),
            end: End::Done("saved".to_owned()),
            bounds: Run::default(),
        };
        let data = ran.to_json();
        assert_eq!(data["steps"][0]["look"], word);
        assert_eq!(data["steps"][0]["agreed"], agreed);
        assert_eq!(!ran.to_text().contains("task goes on"), agreed);
    }
}

#[test]
fn a_step_that_showed_the_model_a_picture_says_so() {
    let step = |pictured| Step {
        said: "wait 5".to_owned(),
        took: Took::Nothing("no reason".to_owned()),
        plain: false,
        pictured,
        timing: Timing::default(),
    };
    let text = |pictured| super::print::step_text(Mode::Background, 2, &step(pictured));
    assert!(text(false).starts_with("step 2: the model said \"wait 5\"\n"));
    let shown = "step 2: the model was shown a picture of the window and said \"wait 5\"\n";
    assert!(text(true).starts_with(shown));
    let json = |pictured| super::print::step_json(&step(pictured));
    assert_eq!(json(false).get("pictured"), None);
    assert_eq!(json(true)["pictured"], true);
}
