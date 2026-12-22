//! Runs the built binary with `mcp --print-config`. The text itself is
//! frozen beside its source, for a fixed path; here the path is this
//! machine's.

use std::path::Path;
use std::process::{Command, Output};

fn print_config(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["mcp", "--print-config"])
        .args(args)
        .output()
        .expect("the offhand binary runs")
}

/// The command line in the first entry, Claude Code's: the executable,
/// then its arguments.
fn first_line(output: &Output) -> Vec<String> {
    let shown = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    let entry = shown.split("\n\n").nth(1).expect("an entry");
    let file: serde_json::Value = serde_json::from_str(entry).expect("a JSON entry");
    let server = &file["mcpServers"]["offhand"];
    let args = server["args"].as_array().expect("a list of arguments");
    std::iter::once(&server["command"])
        .chain(args)
        .map(|word| word.as_str().expect("a string").to_owned())
        .collect()
}

#[test]
fn it_prints_an_entry_for_each_harness_and_serves_nothing() {
    // Standard input is closed, so a server would exit too; the output
    // tells the two apart.
    let output = print_config(&[]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let shown = String::from_utf8_lossy(&output.stdout);
    for name in ["Claude Code:", "Codex:", "Cursor:", "OpenCode:"] {
        assert_eq!(shown.matches(name).count(), 1, "{name}");
    }
    let line = first_line(&output);
    assert_eq!(line.len(), 2, "{line:?}");
    let exe = Path::new(&line[0]);
    assert!(exe.is_absolute(), "{line:?}");
    assert_eq!(
        exe.file_stem(),
        Path::new(env!("CARGO_BIN_EXE_offhand")).file_stem()
    );
    assert_eq!(line[1], "mcp");
}

#[test]
fn the_entry_carries_the_mode_and_an_absolute_config_path() {
    // Printing reads no config file, so this one need not exist.
    let output = print_config(&["--config", "absent.toml", "--mode", "background"]);
    assert_eq!(output.status.code(), Some(0));
    let line = first_line(&output);
    assert_eq!(line[1..4], ["mcp", "--mode", "background"]);
    assert_eq!(line[4], "--config");
    let config = Path::new(&line[5]);
    assert!(config.is_absolute(), "{line:?}");
    assert!(config.ends_with("absent.toml"), "{line:?}");
    assert_eq!(line.len(), 6);
}

#[test]
fn the_entry_carries_read_only() {
    for args in [&["--read-only"][..], &["--read-only", "--mode", "dry-run"]] {
        let output = print_config(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        let line = first_line(&output);
        assert_eq!(line[1..3], ["mcp", "--read-only"], "{args:?}");
        assert_eq!(line.len(), 1 + 1 + args.len(), "{line:?}");
    }
}

/// Through the binary, so that an option the command line took and the
/// program then dropped on its way to the server is seen here.
#[test]
fn the_entry_carries_the_desktop_and_no_watch() {
    let own = ["--mode", "background", "--desktop", "own"];
    let line = first_line(&print_config(&[&own[..], &["--no-watch"]].concat()));
    assert_eq!(
        line[1..6],
        ["mcp", "--mode", "background", "--desktop", "own"]
    );
    assert_eq!(line[6..], ["--no-watch"], "{line:?}");
    // And none where none was given.
    let line = first_line(&print_config(&own));
    assert_eq!(line.len(), 6, "{line:?}");
    assert!(!line.contains(&"--no-watch".to_owned()), "{line:?}");
}

#[test]
fn bad_arguments_exit_with_two_and_print_nothing() {
    for args in [
        // An entry that would start no server is not printed.
        &["--read-only", "--mode", "background"][..],
        &["--mode", "drive", "--read-only"][..],
        &["--mode", "fast"][..],
        &["--mode"][..],
        &["--config"][..],
        &["--json"][..],
    ] {
        let output = print_config(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn help_names_mcp_and_its_options() {
    for args in [&["help"][..], &["mcp", "--help"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
            .args(args)
            .output()
            .expect("the offhand binary runs");
        let shown = String::from_utf8_lossy(&output.stdout);
        for wanted in ["offhand mcp", "Options for mcp:", "--print-config"] {
            assert!(shown.contains(wanted), "{args:?}: {wanted}");
        }
    }
}
