//! Runs the built binary with `bench`. These stop before it reads the
//! screen: the arguments and the config are checked first. What it measures
//! and prints is tested against a scripted desktop and a scripted clock,
//! beside its source.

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

/// Runs `bench --json --window 1` with the config file `config`.
fn bench_with(config: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["bench", "--json", "--window", "1", "--config"])
        .arg(test_file(config))
        // On Linux offhand has a platform where an X11 display is named,
        // so the test for a computer without one names none.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs")
}

#[test]
fn help_lists_the_command_and_its_options() {
    for args in [&["help"][..], &["bench", "--help"][..]] {
        let output = offhand(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        let shown = stdout(&output);
        assert!(shown.contains("offhand bench [options]"), "{args:?}");
        assert!(shown.contains("Options for bench:"), "{args:?}");
        assert!(shown.contains("--runs <count>"), "{args:?}");
    }
}

#[test]
fn argument_errors_exit_with_two_and_measure_nothing() {
    let output = offhand(&["bench", "--runs", "0"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--runs needs a count of runs"));

    let output = offhand(&["bench", "--json", "--runs", "0"]);
    assert_eq!(output.status.code(), Some(2));
    let golden = fs::read_to_string(test_file("golden/bench_invalid_args.json"));
    let golden = golden
        .expect("a readable golden file")
        .replace("\r\n", "\n");
    assert_eq!(stdout(&output), golden);
}

#[test]
fn the_config_is_read_before_the_screen() {
    let output = bench_with("fixtures/absent.toml");
    let shown = stdout(&output);
    assert_eq!(output.status.code(), Some(1));
    assert!(shown.contains(r#""code": "invalid_config""#), "{shown}");
    assert!(shown.contains(r#""command": "bench""#), "{shown}");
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
fn a_bench_is_refused_where_no_platform_exists() {
    let output = bench_with("fixtures/empty.toml");
    let shown = stdout(&output);
    assert_eq!(output.status.code(), Some(1));
    assert!(shown.contains(r#""code": "unsupported""#), "{shown}");
    assert!(shown.contains(NO_SCREEN), "{shown}");
}
