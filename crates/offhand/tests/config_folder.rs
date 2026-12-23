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
