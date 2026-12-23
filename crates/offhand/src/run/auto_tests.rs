//! `offhand run` in auto mode: what it prints of a step, and what its
//! timing log and `offhand replay` say of real input.

use std::fs;

use offhand_core::platform::Answer;
use offhand_core::platform::fake::FakePlatform;
use serde_json::{Value, json};

use super::Outcome;
use super::config_tests::run_with;
use crate::args::ReplayArgs;
use crate::replay;
use crate::test_desktop::desktop;

const SCRIPT: &str = "click #7\ntype \"secret-typed\"\n---\ndone \"opened\"\n";

/// Runs `SCRIPT` with `allow` and `options`. The second value is what
/// `offhand replay` makes of its timing log, as text and as JSON. `test`
/// keeps the files of two tests apart.
fn logged(
    test: &str,
    allow: &str,
    options: &[&str],
    platform: &mut FakePlatform,
) -> (Outcome, (String, Value)) {
    let name = format!("auto-{test}");
    let file = std::env::temp_dir().join(format!("offhand-{}-{name}.jsonl", std::process::id()));
    _ = fs::remove_file(&file);
    let config = format!(
        "[drive]\nallow = \"{allow}\"\n[timing]\nlog = true\nfile = '{}'\n",
        file.display()
    );
    let ran = run_with(&name, &config, SCRIPT, options, platform);
    let log = fs::read_to_string(&file).expect("the log was written");
    assert!(!log.contains("secret"), "{log}");
    let args = |json| ReplayArgs {
        file: file.clone(),
        json,
    };
    let (text, _) = replay::run(&args(false)).expect("the log reads");
    let (_, data) = replay::run(&args(true)).expect("the log reads");
    _ = fs::remove_file(&file);
    (ran, (text, data["runs"][0].clone()))
}

const AUTO: [&str; 4] = ["--mode", "auto", "--app", "mail"];

#[test]
fn a_step_says_how_each_line_ran() {
    let (ran, _) = logged("ways", "always", &AUTO, &mut desktop());
    let text = ran.to_text();
    let said = "  ran 2 lines\n  behind: line 1; with real input: line 2\n";
    assert!(text.contains(said), "{text}");
    let ways = json!([
        { "line": 1, "way": "behind" },
        { "line": 2, "way": "real_input" },
    ]);
    assert_eq!(ran.to_json()["steps"][0]["ways"], ways);
}

#[test]
fn the_log_says_whether_real_input_was_allowed_at_the_start_and_at_the_end() {
    for (allow, answer, start, end) in [
        ("always", None, "allowed", "allowed"),
        ("never", None, "refused", "refused"),
        ("ask", Some(Answer::Yes), "asked", "allowed"),
        ("ask", Some(Answer::No), "asked", "refused"),
    ] {
        let mut platform = desktop();
        if let Some(answer) = answer {
            platform.answer(answer);
        }
        let (_, (text, data)) = logged("log", allow, &AUTO, &mut platform);
        let mode = format!(": auto on the person's desktop, model script, real input {start}\n");
        assert!(text.contains(&mode), "{text}");
        assert!(text.ends_with(&format!(", real input {end}\n")), "{text}");
        assert_eq!(data["real_input"], start);
        assert_eq!(data["end"]["real_input"], end);
    }
}

#[test]
fn no_other_mode_and_no_other_desktop_says_it() {
    let background = ["--mode", "background", "--app", "mail"];
    let own = ["--mode", "auto", "--desktop", "own"];
    for options in [&background[..], &own, &[]] {
        let (ran, (text, data)) = logged("others", "always", options, &mut desktop());
        assert!(!text.contains("real input"), "{options:?}: {text}");
        assert!(data.get("real_input").is_none(), "{options:?}");
        assert!(data["end"].get("real_input").is_none(), "{options:?}");
        assert!(ran.to_json()["steps"][0].get("ways").is_none());
    }
}
