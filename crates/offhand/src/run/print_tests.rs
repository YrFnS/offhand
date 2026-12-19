//! The text of a run shows what the model and the screen said on its own
//! line, escaped and cut; `--json` keeps the whole text.

use super::config_tests::run_with;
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
