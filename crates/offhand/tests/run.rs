//! Runs the built binary with `run`. A dry run reads the window that has
//! the keyboard, which a test does not own, so these stop before a screen
//! is read; what a run does and prints is tested against a scripted
//! desktop, beside the source.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn test_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(relative)
}

/// `run --json` with the test's config and `options`.
fn run_json(options: &[&str]) -> Output {
    let config = test_file("fixtures/empty.toml").display().to_string();
    let fixed = ["run", "--json", "--config", &config];
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args([&fixed[..], options].concat())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn without_a_script_run_says_that_no_model_is_set_up() {
    let golden = fs::read_to_string(test_file("golden/run_no_model.json"))
        .expect("a readable golden file")
        .replace("\r\n", "\n");
    for options in [
        &["tidy the desktop"][..],
        &["tidy the desktop", "--mode", "drive", "--app", "Mail"],
    ] {
        let output = run_json(options);
        assert_eq!(output.status.code(), Some(1), "{options:?}");
        assert_eq!(stdout(&output), golden, "{options:?}");
    }
}

#[test]
fn a_run_that_cannot_start_ends_with_the_code_of_its_error() {
    let script = test_file("fixtures/run_done.txt").display().to_string();
    for (options, exit, code) in [
        // No task, and an option `run` does not have.
        (&["--script", &script][..], 2, "invalid_args"),
        (
            &["a task", "--script", &script, "--stdin"],
            2,
            "invalid_args",
        ),
        // A real mode with no window named, and a script that is not there.
        (
            &["a task", "--script", &script, "--mode", "background"],
            1,
            "invalid_args",
        ),
        (
            &["a task", "--script", "no-such-folder/replies.txt"],
            1,
            "io",
        ),
    ] {
        let output = run_json(options);
        let shown = stdout(&output);
        assert_eq!(output.status.code(), Some(exit), "{options:?}: {shown}");
        assert!(shown.contains(&format!(r#""code": "{code}""#)), "{shown}");
        assert!(shown.contains(r#""command": "run""#), "{shown}");
    }
}

#[test]
fn a_run_with_json_lines_says_its_error_on_one_line() {
    let config = test_file("fixtures/empty.toml").display().to_string();
    let run = |options: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
            .args([&["run", "--json-lines", "--config", &config][..], options].concat())
            .output()
            .expect("the offhand binary runs");
        (output.status.code(), stdout(&output))
    };
    for (options, exit, code) in [
        (&["tidy the desktop"][..], 1, "unsupported"),
        (&[], 2, "invalid_args"),
        (&["a task", "--json"], 2, "invalid_args"),
    ] {
        let (ended, shown) = run(options);
        assert_eq!(ended, Some(exit), "{shown}");
        assert_eq!(shown.matches('\n').count(), 1, "{shown}");
        assert!(shown.contains(&format!(r#""code":"{code}""#)), "{shown}");
        assert!(shown.contains(r#""ok":false"#), "{shown}");
    }
}
