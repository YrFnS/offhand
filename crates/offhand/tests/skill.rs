//! Runs the built binary with `skill`. The command prints the skill file
//! that ships in it and reads nothing: no screen, no config file. What the
//! file says is held to the parsers beside its source, in `skill_tests`.

use std::process::{Command, Output};

/// The file as the repository holds it.
const FILE: &[u8] = include_bytes!("../skill/SKILL.md");

/// The binary with no display named to it and no config folder to find,
/// so that a command which looked for either would not find one.
fn offhand(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("APPDATA")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("HOME")
        .output()
        .expect("the offhand binary runs")
}

#[test]
fn skill_prints_the_file_byte_for_byte() {
    let output = offhand(&["skill"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    // Every byte, line endings included: nothing is replaced on the way.
    assert!(output.stdout == FILE, "standard output is not the file");
    assert!(!FILE.contains(&b'\r'), "the file has one line ending");
}

#[test]
fn skill_takes_no_option_and_json_is_refused() {
    for option in ["--json", "--config", "extra"] {
        let output = offhand(&["skill", option]);
        assert_eq!(output.status.code(), Some(2), "{option}");
        assert!(output.stdout.is_empty(), "{option}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains(option), "{option}: {said}");
    }
}

#[test]
fn help_names_skill() {
    for args in [&["help"][..], &["skill", "--help"][..]] {
        let shown = String::from_utf8_lossy(&offhand(args).stdout).into_owned();
        assert!(shown.contains("offhand skill"), "{args:?}");
        assert!(shown.contains("It takes no option"), "{args:?}");
    }
}
