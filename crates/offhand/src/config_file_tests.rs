//! What loading a config file settles of the browser's profile folder:
//! where it is, and that it is none of a browser's own.

use std::fs;
use std::path::{Path, PathBuf};

use offhand_core::error::ErrorCode;

use crate::config_file::load;

/// A new, empty folder for one test, in the system's temporary folder,
/// removed when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

fn scratch(name: &str) -> Scratch {
    let folder = format!("offhand-config-file-{}-{name}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the temporary folder is made");
    Scratch(folder)
}

/// A config file in `folder` that names `profile` as the browser's folder.
fn file(folder: &Path, profile: &Path) -> PathBuf {
    let file = folder.join("config.toml");
    let text = format!("[browser]\nprofile = '{}'\n", profile.display());
    fs::write(&file, text).expect("the config file is written");
    file
}

#[test]
fn a_file_that_names_a_browsers_own_profile_folder_is_refused_by_its_name() {
    let folder = scratch("theirs");
    let theirs = folder.join("User Data");
    fs::create_dir_all(theirs.join("Default")).expect("folders are made");
    fs::write(theirs.join("Local State"), "{}").expect("a file is written");
    fs::write(theirs.join("Default").join("Cookies"), "theirs").expect("a file is written");
    for profile in [theirs.clone(), theirs.join("Default"), theirs.join("Agent")] {
        let file = file(&folder, &profile);
        let error = load(Some(&file)).expect_err("their folder is refused");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{error}");
        let said = &error.message;
        assert!(said.starts_with(&file.display().to_string()), "{said}");
        assert!(said.contains("browser.profile is `"), "{said}");
    }
    let cookies = fs::read_to_string(theirs.join("Default").join("Cookies"));
    assert_eq!(cookies.expect("the file is there"), "theirs");
}

#[test]
fn a_folder_of_offhands_own_is_taken_and_a_relative_one_is_under_its_data_folder() {
    let folder = scratch("own");
    let own = folder.join("profile");
    let config = load(Some(&file(&folder, &own))).expect("the folder is not there yet");
    assert_eq!(config.browser.profile, own);
    // Loading makes no folder and marks none: only a start does.
    assert!(!own.exists());

    let relative = file(&folder, Path::new("offhand-test-no-such-profile"));
    let config = load(Some(&relative)).expect("the folder is not there");
    let profile = config.browser.profile;
    // Where the OS names no data folder the path stays as it was written.
    if profile.is_absolute() {
        let under = Path::new("offhand").join("offhand-test-no-such-profile");
        assert!(profile.ends_with(under), "{}", profile.display());
    }
}
