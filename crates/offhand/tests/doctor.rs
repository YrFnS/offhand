//! Runs the built binary with `doctor`. What it prints for each set of
//! facts is frozen beside its source; here the facts are this machine's, so
//! the tests give it a settings file that is wrong and look only at what
//! follows from that. The command posts no input and reads no window.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The binary, with no display named to it. On Linux `doctor` asks the X
/// server `DISPLAY` names whether it answers, and no test here looks at that
/// answer, so none reaches the display of the computer it runs on.
fn binary() -> Command {
    let mut binary = Command::new(env!("CARGO_BIN_EXE_offhand"));
    binary.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    binary
}

fn offhand(args: &[&str]) -> Output {
    binary()
        .args(args)
        .output()
        .expect("the offhand binary runs")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn doctor(config: &str, more: &[&str]) -> Output {
    binary()
        .args(["doctor", "--config"])
        .arg(fixture(config))
        .args(more)
        .output()
        .expect("the offhand binary runs")
}

#[test]
fn a_bad_settings_file_is_a_problem_that_names_the_key() {
    for (file, key) in [("typo.toml", "defualt_mode"), ("bad_key.toml", "ctrl+nope")] {
        let output = doctor(file, &[]);
        assert_eq!(output.status.code(), Some(1), "{file}");
        let shown = String::from_utf8_lossy(&output.stdout);
        let first = shown.lines().next().expect("a first line");
        assert!(first.starts_with("problem  config: "), "{file}");
        assert!(first.contains(file) && first.contains(key), "{file}");
        // Under it, what to do; then the other checks, which still ran.
        assert!(
            shown
                .lines()
                .nth(1)
                .is_some_and(|fix| fix.starts_with("         "))
        );
        assert!(
            shown.lines().any(|line| line.contains(" platform: ")),
            "{file}"
        );
        assert!(
            shown
                .lines()
                .last()
                .is_some_and(|sum| sum.contains("problem"))
        );
    }
}

#[test]
fn json_carries_the_same_checks_in_the_envelope() {
    let output = doctor("typo.toml", &["--json"]);
    assert_eq!(output.status.code(), Some(1));
    let printed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("one JSON object");
    assert_eq!(printed["command"], "doctor");
    // `ok` follows the exit code, and the checks are kept beside it.
    assert_eq!(printed["ok"], false);
    assert!(printed["error"].is_null());
    let checks = printed["data"]["checks"].as_array().expect("the checks");
    let names: Vec<&str> = checks
        .iter()
        .map(|check| check["name"].as_str().expect("a name"))
        .collect();
    #[cfg(not(target_os = "linux"))]
    let expected = [
        "config",
        "platform",
        "screen reading",
        "acting behind the front window",
        "stop key",
        "administrator windows",
    ];
    // Linux asks the X server what drive mode needs, and has no administrator.
    #[cfg(target_os = "linux")]
    let expected = [
        "config",
        "platform",
        "screen reading",
        "acting behind the front window",
        "xwayland",
        "drive input",
        "the person's own input",
        "stop key",
        "window list",
        "screenshots",
        "the agent's own desktop",
    ];
    assert_eq!(names, expected);
    assert_eq!(checks[0]["status"], "problem");
    let message = checks[0]["message"].as_str().expect("a message");
    assert!(message.contains("defualt_mode"));
    assert!(printed["data"]["problems"].as_u64() >= Some(1));
}

#[test]
fn a_valid_settings_file_is_ok() {
    let output = doctor("strict.toml", &[]);
    let shown = String::from_utf8_lossy(&output.stdout);
    let first = shown.lines().next().expect("a first line");
    assert!(first.starts_with("ok       config: "));
    assert!(first.contains("strict.toml"));
}

/// The binary runs with the access token of the test that starts it, so what
/// it says of administrator is held to what Windows says of this process:
/// elevated on GitHub's runner, and not at most desks. The line is printed
/// for the log of a run (`scripts/windows-desktop-tests.sh`).
#[cfg(windows)]
#[test]
fn the_administrator_line_says_what_windows_says_of_this_process() {
    let elevated = offhand_windows::elevated();
    let output = doctor("strict.toml", &[]);
    let shown = String::from_utf8_lossy(&output.stdout);
    let line = shown
        .lines()
        .find(|line| line.contains(" administrator windows: "));
    let line = line.expect("a line about administrator");
    println!("RAN: this process is elevated: {elevated:?}, and doctor says: {line}");
    let (status, says) = match elevated {
        Some(true) => ("ok ", "offhand runs as administrator, so it can also read"),
        Some(false) => (
            "ok ",
            "offhand does not run as administrator, so it cannot read",
        ),
        None => (
            "unknown ",
            "would not say whether offhand runs as administrator",
        ),
    };
    assert!(line.starts_with(status) && line.contains(says), "{line}");
}

/// The binary these tests run is told of no display, whatever display the
/// computer that runs them has: the platform line says that none was found.
#[cfg(target_os = "linux")]
#[test]
fn no_display_is_named_to_the_binary() {
    let output = doctor("strict.toml", &["--json"]);
    let printed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("one JSON object");
    assert_eq!(
        printed["data"]["checks"][1]["message"],
        "no display server was found: neither DISPLAY nor WAYLAND_DISPLAY is set"
    );
}

#[test]
fn help_lists_the_command() {
    for args in [&["help"][..], &["doctor", "--help"][..]] {
        let output = offhand(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(shown.contains("offhand doctor [options]"), "{args:?}");
        assert!(shown.contains("doctor changes nothing"), "{args:?}");
    }
}

#[test]
fn bad_arguments_exit_with_two() {
    let output = offhand(&["doctor", "extra"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());

    let output = offhand(&["doctor", "--json", "--fix"]);
    assert_eq!(output.status.code(), Some(2));
    let printed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("one JSON object");
    assert_eq!(printed["command"], "doctor");
    assert_eq!(printed["error"]["code"], "invalid_args");
}

#[test]
fn a_home_spelled_with_more_slashes_does_not_show_the_account_name() {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let root = if cfg!(windows) { r"C:\Users" } else { "/home" };
    for (home, named) in [("/zaphod/", "/zaphod/"), ("/zaphod", "//zaphod/")] {
        let output = binary()
            .args(["doctor", "--config", &format!("{root}{named}no.toml")])
            .env(variable, format!("{root}{home}"))
            .output()
            .expect("the offhand binary runs");
        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(shown.contains("no.toml") && shown.contains('~'), "{shown}");
        assert!(!shown.contains("zaphod"), "{shown}");
    }
}
