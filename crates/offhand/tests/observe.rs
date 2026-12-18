//! Runs the built binary with `observe --screenshot`. These stop before it
//! reads the screen: the arguments and the config are checked first. What it
//! prints and writes is tested against a scripted desktop, beside its source.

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

/// `observe --json` on a window no desktop has, with a picture asked for in
/// a file that no test run before left behind, and `config`.
fn with_picture(test: &str, config: &str) -> (Output, PathBuf) {
    let name = format!("offhand-observe-cli-{}-{test}.png", std::process::id());
    let file = std::env::temp_dir().join(name);
    assert!(!file.exists());
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["observe", "--json", "--window", "0", "--screenshot"])
        .arg(&file)
        .arg("--config")
        .arg(test_file(config))
        // No display is named to the binary, so that it reads no screen on
        // a Linux computer that has one.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs");
    (output, file)
}

/// Why offhand reads no screen: on Linux, no X11 display is named to it;
/// on macOS, it has no platform yet.
#[cfg(not(windows))]
const NO_SCREEN: &str = if cfg!(target_os = "linux") {
    "no X11 display was found: DISPLAY is not set; run offhand inside an X11 desktop session"
} else {
    "offhand cannot read the screen on this OS yet"
};

#[test]
fn help_lists_the_option() {
    for args in [&["help"][..], &["observe", "--help"][..]] {
        let output = offhand(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(shown.contains("--screenshot <file.png>"), "{args:?}");
    }
}

#[test]
fn a_screenshot_with_no_file_exits_with_two() {
    let output = offhand(&["observe", "--window", "0", "--screenshot"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--screenshot needs a value"));
}

#[test]
fn the_config_is_read_before_the_screen() {
    let (output, file) = with_picture("config", "fixtures/absent.toml");
    let shown = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1));
    assert!(shown.contains(r#""code": "invalid_config""#), "{shown}");
    assert!(!file.exists());
}

/// offhand reads and captures the screen on Windows only, so far.
#[cfg(not(windows))]
#[test]
fn a_screenshot_is_refused_where_no_platform_exists() {
    let (output, file) = with_picture("unsupported", "fixtures/empty.toml");
    let shown = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1));
    assert!(shown.contains(r#""code": "unsupported""#), "{shown}");
    assert!(shown.contains(NO_SCREEN), "{shown}");
    assert!(!file.exists());
}
