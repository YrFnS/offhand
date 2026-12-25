//! Runs the built binary with `apps` and `displays`. These stop before
//! either reads the screen: the arguments and the config are checked first.
//! What the two print is tested against a scripted desktop, beside their
//! source, and on the real desktop in the Windows crate.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const COMMANDS: [&str; 2] = ["apps", "displays"];

fn offhand(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        // On Linux offhand has a platform where an X11 display is named,
        // so the test for a computer without one names none.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs")
}

fn test_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(relative)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

/// Runs `command` with `--json` and a config file.
fn with_config(command: &str, config: &str) -> Output {
    let config = test_file(config);
    offhand(&[command, "--json", "--config", &config.to_string_lossy()])
}

#[test]
fn help_lists_both_commands() {
    for (args, commands) in [
        (&["help"][..], COMMANDS.as_slice()),
        (&["apps", "--help"], &["apps"]),
        (&["displays", "-h"], &["displays"]),
    ] {
        let output = offhand(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        let shown = stdout(&output);
        for command in commands {
            let usage = format!("  offhand {command} [options]");
            assert!(shown.contains(&usage), "{args:?}: {command}");
        }
    }
}

#[test]
fn argument_errors_exit_with_two() {
    for command in COMMANDS {
        let output = offhand(&[command, "extra"]);
        assert_eq!(output.status.code(), Some(2), "{command}");
        assert!(output.stdout.is_empty(), "{command}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains("unexpected argument `extra`"), "{command}");

        let output = offhand(&[command, "extra", "--json"]);
        assert_eq!(output.status.code(), Some(2), "{command}");
        let golden = test_file(&format!("golden/{command}_invalid_args.json"));
        let golden = fs::read_to_string(golden).expect("a readable golden file");
        assert_eq!(stdout(&output), golden.replace("\r\n", "\n"), "{command}");
    }
}

#[test]
fn the_config_is_read_before_the_screen() {
    for command in COMMANDS {
        let output = with_config(command, "fixtures/absent.toml");
        let shown = stdout(&output);
        assert_eq!(output.status.code(), Some(1), "{command}");
        assert!(shown.contains(r#""code": "invalid_config""#), "{shown}");
        let named = format!(r#""command": "{command}""#);
        assert!(shown.contains(&named), "{shown}");
    }
}

/// Why offhand reads no screen: on Linux, no X11 display is named to it;
/// on macOS, it has no platform yet.
#[cfg(not(windows))]
const NO_SCREEN: &str = if cfg!(target_os = "linux") {
    "no X11 display was found: DISPLAY is not set; run offhand inside an X11 desktop session"
} else {
    "offhand cannot read the screen on this OS yet"
};

/// offhand reads the screen on Windows only, so far.
#[cfg(not(windows))]
#[test]
fn listing_is_refused_where_no_platform_exists() {
    for command in COMMANDS {
        let output = with_config(command, "fixtures/empty.toml");
        let shown = stdout(&output);
        assert_eq!(output.status.code(), Some(1), "{command}");
        assert!(shown.contains(r#""code": "unsupported""#), "{shown}");
        assert!(shown.contains(NO_SCREEN), "{shown}");
    }
}
