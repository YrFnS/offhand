//! Runs the built binary with `screenshot`. These stop before it captures
//! anything: the arguments and the config are checked first. What it writes
//! and prints is tested against a scripted desktop, beside its source, and
//! on the real desktop in the Windows crate.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn offhand(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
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

/// A file name in the temporary folder that no test run before left behind.
fn out(test: &str) -> PathBuf {
    let name = format!("offhand-screenshot-cli-{}-{test}.png", std::process::id());
    let file = std::env::temp_dir().join(name);
    assert!(!file.exists());
    file
}

#[test]
fn help_lists_the_command_and_its_options() {
    for args in [&["help"][..], &["screenshot", "--help"][..]] {
        let output = offhand(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        let shown = stdout(&output);
        assert!(shown.contains("offhand screenshot [options]"), "{args:?}");
        assert!(shown.contains("Options for screenshot:"), "{args:?}");
        assert!(shown.contains("--display <number>"), "{args:?}");
    }
}

#[test]
fn argument_errors_exit_with_two_and_capture_nothing() {
    let output = offhand(&["screenshot", "--display", "1"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("screenshot needs --out"));

    let output = offhand(&["screenshot", "--json", "--display", "1"]);
    assert_eq!(output.status.code(), Some(2));
    let golden = fs::read_to_string(test_file("golden/screenshot_invalid_args.json"));
    let golden = golden
        .expect("a readable golden file")
        .replace("\r\n", "\n");
    assert_eq!(stdout(&output), golden);

    let file = out("both");
    let path = file.display().to_string();
    let both = ["screenshot", "--out", &path, "--display", "1", "--app", "x"];
    let output = offhand(&both);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("a window or --display, not both"));
    assert!(!file.exists());
}

#[test]
fn the_config_is_read_before_the_screen() {
    let file = out("config");
    let config = test_file("fixtures/absent.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["screenshot", "--json", "--display", "1", "--out"])
        .arg(&file)
        .arg("--config")
        .arg(config)
        .output()
        .expect("the offhand binary runs");
    let shown = stdout(&output);
    assert_eq!(output.status.code(), Some(1));
    assert!(shown.contains(r#""code": "invalid_config""#), "{shown}");
    assert!(shown.contains(r#""command": "screenshot""#), "{shown}");
    assert!(!file.exists());
}

/// Why offhand reads no screen: on Linux, no X11 display is named to it;
/// on macOS, it has no platform yet.
#[cfg(not(windows))]
const NO_SCREEN: &str = if cfg!(target_os = "linux") {
    "no X11 display was found: DISPLAY is not set; run offhand inside an X11 desktop session"
} else {
    "offhand cannot read the screen on this OS yet"
};

/// offhand captures the screen on Windows only, so far.
#[cfg(not(windows))]
#[test]
fn a_screenshot_is_refused_where_no_platform_exists() {
    let file = out("unsupported");
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["screenshot", "--json", "--display", "1", "--out"])
        .arg(&file)
        .arg("--config")
        .arg(test_file("fixtures/empty.toml"))
        // On Linux offhand has a platform where an X11 display is named,
        // so the test for a computer without one names none.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs");
    let shown = stdout(&output);
    assert_eq!(output.status.code(), Some(1));
    assert!(shown.contains(r#""code": "unsupported""#), "{shown}");
    assert!(shown.contains(NO_SCREEN), "{shown}");
    assert!(!file.exists());
}
