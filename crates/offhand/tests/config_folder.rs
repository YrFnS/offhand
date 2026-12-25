//! Runs the built binary with no `--config` in a folder that holds a config
//! file, as a project an agent works in could. The variable that names the
//! OS config folder leads there only when it holds the whole path.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The variables that name the config folder, and the file under each.
const PLACES: &[(&str, &str)] = if cfg!(windows) {
    &[("APPDATA", "offhand/config.toml")]
} else if cfg!(target_os = "macos") {
    &[("HOME", "Library/Application Support/offhand/config.toml")]
} else {
    &[
        ("XDG_CONFIG_HOME", "offhand/config.toml"),
        ("HOME", ".config/offhand/config.toml"),
    ]
};

/// Whether a dry run started in `folder`, with `variable` set to `value`,
/// lets a shortcut through that the defaults ask about.
fn runs_unasked(folder: &Path, variable: &str, value: &Path) -> bool {
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["act", "--json", "key alt+f4"])
        .current_dir(folder)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", env!("CARGO_TARGET_TMPDIR"))
        .env("USERPROFILE", env!("CARGO_TARGET_TMPDIR"))
        .env(variable, value)
        .output()
        .expect("the offhand binary runs");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
    !said.contains("`alt+f4` is a risk shortcut")
}

#[test]
fn an_empty_or_relative_variable_does_not_load_the_rules_of_the_current_folder() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("config-folder");
    for (variable, file) in PLACES {
        for root in [folder.clone(), folder.join("sub")] {
            let file = root.join(file);
            fs::create_dir_all(file.parent().expect("a folder")).expect("folders are made");
            fs::write(&file, "[safety]\nrisk_keys = []\n").expect("the file is written");
        }
        assert!(
            runs_unasked(&folder, variable, &folder),
            "{variable}: a whole path is read"
        );
        for value in ["", ".", "sub"] {
            assert!(
                !runs_unasked(&folder, variable, Path::new(value)),
                "{variable}=`{value}` loaded the file of the current folder"
            );
        }
    }
}

#[test]
fn stop_reads_on_past_an_error_in_the_file_and_says_so_on_one_line() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("broken-config");
    fs::create_dir_all(&home).expect("a folder");
    let file = home.join("bad.toml");
    let stop = |text: &str| {
        fs::write(&file, text).expect("the file is written");
        let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
            .args(["stop", "--all", "--config"])
            .arg(&file)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .output()
            .expect("the offhand binary runs");
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        (
            output.status.code(),
            text(&output.stdout),
            text(&output.stderr),
        )
    };
    // The folder is known, so it is known that nobody is at work.
    let (code, printed, said) = stop("defualt_mode = 1\n");
    assert_eq!((code, printed.as_str()), (Some(0), "no agent is at work\n"));
    assert!(
        said.starts_with("offhand: warning: the config file has an error, and only agents.folder"),
        "{said}"
    );
    let (code, printed, said) = stop("x = = 1\n");
    assert_eq!((code, printed.as_str()), (Some(1), ""));
    let error = "bad.toml: line 1, column 5, at `x = = 1`: extra `=`, expected nothing)\n";
    assert!(said.ends_with(error), "{said}");
    let folder = home.join(".offhand").join("agents");
    assert!(said.contains(&folder.display().to_string()), "{said}");
    assert!(
        !said.contains("\\u{a}") && said.lines().count() == 1,
        "{said}"
    );
}
