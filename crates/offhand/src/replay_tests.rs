//! `offhand replay` prints the runs of a timing log as the golden files
//! say, and refuses a file that holds a line that is no record.

use std::fs;
use std::path::PathBuf;

use offhand_core::error::ErrorCode;
use serde_json::Value;

use crate::args::{Cli, ReplayArgs, parse};
use crate::replay::run;
use crate::test_desktop::{golden, printed};

/// The golden log the records of `step_log` are held to.
fn golden_log() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/step_log.jsonl")
}

/// A log in the temporary folder that holds `text`, removed when the test
/// ends.
struct Log(PathBuf);

impl Log {
    fn new(test: &str, text: &str) -> Self {
        let name = format!("offhand-replay-{}-{test}.jsonl", std::process::id());
        let file = std::env::temp_dir().join(name);
        fs::write(&file, text).expect("the temporary folder takes a file");
        Self(file)
    }

    fn args(&self) -> ReplayArgs {
        ReplayArgs {
            file: self.0.clone(),
            json: false,
        }
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

#[test]
fn the_text_and_the_json_are_as_the_golden_files_say() {
    // Each form is built only when it is the one asked for.
    let form = |json| {
        let file = golden_log();
        run(&ReplayArgs { file, json }).expect("the golden log reads")
    };
    assert_eq!(form(false), (golden("replay.txt"), Value::Null));
    let (text, data) = form(true);
    assert_eq!(text, "");
    assert_eq!(printed("replay", data), golden("replay.json"));
}

#[test]
fn runs_that_share_a_file_are_told_apart_and_a_missing_record_is_said() {
    let lines: Vec<String> = fs::read_to_string(golden_log())
        .expect("the golden log reads")
        .lines()
        .map(str::to_owned)
        .collect();
    let other = |line: &str| line.replace("1766140000000-4242", "1766140000001-4243");
    // The second run's start and first step come between the first's, and
    // its end is missing; a blank line is passed over.
    let text = [
        lines[0].clone(),
        other(&lines[0]),
        lines[1].clone(),
        String::new(),
        other(&lines[1]),
        lines[6].clone(),
    ]
    .join("\n");
    let log = Log::new("two", &text);
    let (text, _) = run(&log.args()).expect("the log reads");
    let json = ReplayArgs {
        json: true,
        ..log.args()
    };
    let (_, data) = run(&json).expect("the log reads");
    let runs = data["runs"].as_array().expect("a list of runs");
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0]["steps"].as_array().map(Vec::len), Some(1));
    assert_eq!(runs[0]["end"]["state"], "failed");
    assert_eq!(runs[1]["run"], "1766140000001-4243");
    assert!(runs[1]["end"].is_null());
    assert!(text.ends_with("  no end record\n"), "{text}");
    let empty = Log::new("empty", "");
    assert_eq!(run(&empty.args()).unwrap().0, "the log holds no run\n");
}

#[test]
fn a_line_that_is_no_record_refuses_the_whole_file_and_names_the_line() {
    let first = fs::read_to_string(golden_log()).expect("the golden log reads");
    let first = first.lines().next().expect("a first line").to_owned();
    let log = Log::new("bad", &format!("{first}\n{{\"record\":\"step\"}}\n"));
    let error = run(&log.args()).expect_err("the second line is no record");
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.message.starts_with("line 2 of "), "{}", error.message);
    assert!(
        error.message.ends_with("`run` is missing"),
        "{}",
        error.message
    );
    let missing = ReplayArgs {
        file: std::env::temp_dir().join("offhand-replay-no-such-log.jsonl"),
        json: false,
    };
    assert_eq!(run(&missing).unwrap_err().code, ErrorCode::Io);
}

#[test]
fn a_line_longer_than_a_record_and_one_that_is_not_text_are_refused() {
    // No line break in more than a megabyte: the read stops there.
    let long = Log::new("long", &"1".repeat((1 << 20) + 1));
    let error = run(&long.args()).expect_err("no record is that long");
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.message.starts_with("line 1 of "), "{}", error.message);
    assert!(
        error.message.ends_with("it is longer than 1048576 bytes"),
        "{}",
        error.message
    );
    // A line of just that many bytes is read, and is no record.
    let most = Log::new("most", &format!("\"{}\"\n", "a".repeat((1 << 20) - 3)));
    let error = run(&most.args()).expect_err("a word is no record");
    assert!(
        error.message.ends_with("it is not a JSON object"),
        "{}",
        error.message
    );
    let bytes = Log::new("bytes", "");
    fs::write(&bytes.0, [b'{', 0xff, b'}', b'\n']).expect("the file takes bytes");
    let error = run(&bytes.args()).expect_err("0xff is in no text");
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(
        error.message.contains("it is not text"),
        "{}",
        error.message
    );
}

#[test]
fn replay_takes_one_file_and_json_and_nothing_else() {
    let cli = |args: &[&str]| parse(args.iter().map(|arg| (*arg).to_owned()));
    let replay = |file: &str, json| {
        Ok(Cli::Replay(ReplayArgs {
            file: PathBuf::from(file),
            json,
        }))
    };
    assert_eq!(cli(&["replay", "a.jsonl"]), replay("a.jsonl", false));
    assert_eq!(
        cli(&["replay", "--json", "a.jsonl"]),
        replay("a.jsonl", true)
    );
    assert_eq!(cli(&["replay", "--help"]), Ok(Cli::Help));
    for bad in [
        &["replay"][..],
        &["replay", "a", "b"],
        &["replay", "a", "--config", "c"],
    ] {
        let error = cli(bad).expect_err("refused");
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{bad:?}");
    }
    assert_eq!(
        cli(&["replay", "a"]).map(|cli| cli.place()),
        Ok((None, false))
    );
    assert!(crate::HELP.contains("  offhand replay [options] FILE  "));
}

#[test]
fn a_step_that_was_counted_says_its_tokens_and_no_other_step_does() {
    let lines = fs::read_to_string(golden_log()).expect("the golden log reads");
    let counted = "\"input_tokens\":1200,\"output_tokens\":34,\"record\":\"step\"";
    let lines = lines.replacen("\"record\":\"step\"", counted, 1);
    assert!(lines.contains(counted), "the first step is counted");
    let log = Log::new("tokens", &lines);
    let (text, _) = run(&log.args()).expect("the log reads");
    let first = text.lines().nth(1).expect("the first step");
    assert!(
        first.ends_with("response none, tokens 1200 in 34 out"),
        "{first}"
    );
    assert_eq!(text.matches("tokens").count(), 1, "{text}");
    let json = ReplayArgs {
        json: true,
        ..log.args()
    };
    let (_, data) = run(&json).expect("the log reads");
    let steps = &data["runs"][0]["steps"];
    assert_eq!(steps[0]["input_tokens"], 1200, "{steps}");
    assert_eq!(steps[0]["output_tokens"], 34);
    assert_eq!(steps[1].get("input_tokens"), None, "{steps}");
}
