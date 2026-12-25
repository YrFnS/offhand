//! What loading a config file settles of the browser's profile folder:
//! where it is and how it is spelled, without reading it.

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

/// The watch window reads the file again while it is there.
#[test]
fn the_config_says_which_file_it_came_from() {
    let folder = scratch("watched");
    let file = file(&folder, &folder.join("profile"));
    let config = load(Some(&file)).expect("a valid config");
    assert_eq!(config.watch.file, Some(file));
}

/// Every command loads the config, so loading reads no folder: one that
/// cannot be read, or is a browser's own, fails the start of a browser
/// (see the Windows platform's tests) and no other command.
#[test]
fn loading_reads_no_folder_and_refuses_one_by_its_spelling_alone() {
    let folder = scratch("theirs");
    let theirs = folder.join("User Data");
    fs::create_dir_all(theirs.join("Default")).expect("folders are made");
    fs::write(theirs.join("Local State"), "{}").expect("a file is written");
    for profile in [theirs.clone(), theirs.join("Default"), theirs.join("Agent")] {
        let config = load(Some(&file(&folder, &profile))).expect("no folder is read");
        assert_eq!(config.browser.profile, profile);
    }
    // The spelling Windows reads as their folder is refused, by file name.
    let spaced = PathBuf::from(format!("{} ", theirs.display()));
    let file = file(&folder, &spaced);
    let error = load(Some(&file)).expect_err("the spelling is refused");
    assert_eq!(error.code, ErrorCode::InvalidConfig, "{error}");
    let said = &error.message;
    assert!(said.starts_with(&file.display().to_string()), "{said}");
    assert!(said.contains("ends in a space or a dot"), "{said}");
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

#[test]
fn a_relative_key_file_is_the_one_beside_the_config_file() {
    let folder = scratch("keys");
    let file = folder.join("vendor.toml");
    let named = |key_file: &str| {
        let text = format!(
            "[harness]\nname = 'vendor'\nmodel = 'openai:some-model'\nkey_file = '{key_file}'\n"
        );
        fs::write(&file, text).expect("the file is written");
        load(Some(&file)).expect("a valid config").harness.key_file
    };
    assert_eq!(named("keys"), folder.join("keys"));
    let whole = folder.join("other").join("keys");
    assert_eq!(named(&whole.display().to_string()), whole);
}
