//! Runs the built binary: `--help` after a command, and how a command that
//! failed says why in text.

use std::process::{Command, Output};

fn offhand(args: &[&str]) -> Output {
    // With no config file of the person's, whatever this computer has.
    let nowhere = env!("CARGO_TARGET_TMPDIR");
    let mut binary = Command::new(env!("CARGO_BIN_EXE_offhand"));
    for folder in ["HOME", "APPDATA", "XDG_CONFIG_HOME"] {
        binary.env(folder, nowhere);
    }
    binary.args(args).output().expect("the offhand binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn help_names_every_command_and_one_command_shows_its_own() {
    let usage = |args: &[&str]| -> Vec<String> {
        let shown = stdout(&offhand(args));
        let lines = shown.lines().filter(|line| line.starts_with("  offhand "));
        let words = lines.map(|line| {
            line.split_whitespace()
                .take(2)
                .collect::<Vec<_>>()
                .join(" ")
        });
        words.collect()
    };
    let all = usage(&["help"]);
    for command in ["offhand windows", "offhand observe", "offhand act"] {
        assert!(all.iter().any(|named| named == command), "{command}");
    }
    assert_eq!(usage(&["observe", "--help"]), ["offhand observe"]);
    assert_eq!(usage(&["windows", "-h"]), ["offhand windows"]);
    assert_eq!(usage(&["act", "wait 1", "--help"]), ["offhand act"]);
    let of_mcp = stdout(&offhand(&["mcp", "--help"]));
    assert!(of_mcp.contains("--read-only") && !of_mcp.contains("--snapshot"));
}

#[test]
fn a_failed_command_says_its_code_in_text_too() {
    let failed = |output: &Output| String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
    let output = offhand(&["act", "--mode", "dry-run", "fly #4"]);
    assert_eq!(output.status.code(), Some(1));
    let said = failed(&output);
    assert!(said.starts_with("offhand: invalid_command: "), "{said}");
    let output = offhand(&["observe", "--role", "wizard"]);
    let said = failed(&output);
    assert!(
        said.starts_with("offhand: invalid_args: unknown role `wizard`"),
        "{said}"
    );
}
