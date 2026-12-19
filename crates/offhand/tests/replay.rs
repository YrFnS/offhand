//! Runs the built binary with `replay`, which reads one file and nothing
//! else, so it runs the same on every system.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn test_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(relative)
}

fn offhand(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs")
}

fn read(relative: &str) -> String {
    fs::read_to_string(test_file(relative))
        .expect("a readable golden file")
        .replace("\r\n", "\n")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn replay_prints_the_golden_log_as_text_and_as_json() {
    let log = test_file("golden/step_log.jsonl").display().to_string();
    let output = offhand(&["replay", &log]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), read("golden/replay.txt"));
    let output = offhand(&["replay", "--json", &log]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), read("golden/replay.json"));
}

#[test]
fn a_file_that_is_no_log_and_a_missing_file_end_with_one() {
    // A config file is TOML, not a line of JSON.
    let config = test_file("fixtures/strict.toml").display().to_string();
    let output = offhand(&["replay", "--json", &config]);
    assert_eq!(output.status.code(), Some(1));
    let printed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(printed["error"]["code"], "invalid_args");
    let output = offhand(&["replay", "--json", "no-such-timing-log.jsonl"]);
    assert_eq!(output.status.code(), Some(1));
    let printed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(printed["error"]["code"], "io");
    // No file named is an argument error.
    assert_eq!(offhand(&["replay"]).status.code(), Some(2));
}
