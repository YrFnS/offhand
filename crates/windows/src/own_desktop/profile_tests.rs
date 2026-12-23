//! Which folder the browser of the agent's own desktop may run on, how one
//! session holds it, and what shows that a browser uses it. Which folder
//! each of several sessions gets is in `profile_turn_tests`. Nothing here
//! starts a browser.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use offhand_core::config::{MARK, PROFILE_CHARS};
use offhand_core::error::ErrorCode;

use super::profile::Profile;
use super::profile_files::{holds_nothing, listing, written};

/// A new, empty folder for one test, in the system's temporary folder,
/// removed when the test ends.
pub(super) struct Scratch(PathBuf);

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

pub(super) fn scratch(name: &str) -> Scratch {
    let folder = format!("offhand-own-browser-unit-{}-{name}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the temporary folder is made");
    Scratch(folder)
}

pub(super) fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("the folder is read");
    let mut names: Vec<String> = entries
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn a_folder_offhand_may_not_use_is_not_taken_and_nothing_in_it_is_removed() {
    // A browser's own profile folder, with `keep_profile` off.
    let theirs = scratch("theirs");
    fs::write(theirs.join("Local State"), "{}").expect("a file is written");
    fs::write(theirs.join("Cookies"), "theirs").expect("a file is written");
    for folder in [theirs.to_path_buf(), theirs.join("inside")] {
        let refused = Profile::take(&folder, false)
            .err()
            .expect("it is not offhand's");
        assert_eq!(refused.code, ErrorCode::InvalidConfig, "{refused}");
    }
    assert_eq!(names(&theirs), ["Cookies", "Local State"]);
    assert!(!theirs.join(MARK).exists());
    // A path that is not whole names no folder.
    let refused = Profile::take(Path::new("browser"), true)
        .err()
        .expect("no folder");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("browser.profile"), "{refused}");
}

#[test]
fn one_session_has_the_folder_at_a_time() {
    let held = scratch("held");
    let folder = held.join("profile");
    let first = Profile::take(&folder, true).expect("the folder is made and taken");
    assert_eq!(names(&folder), [MARK]);
    let refused = Profile::take(&folder, true).err().expect("it is held");
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(
        refused.message.contains("another session of offhand"),
        "{refused}"
    );
    drop(first);
    // A folder offhand marked is its own again for the next session.
    fs::write(folder.join("Local State"), "{}").expect("a file is written");
    assert!(Profile::take(&folder, true).is_ok());
}

#[test]
fn a_kept_folder_stays_as_it_was_and_one_not_kept_is_emptied_before_and_after() {
    let kept = scratch("kept");
    let folder = kept.join("profile");
    let fill = |folder: &Path| {
        fs::write(folder.join("Local State"), "{}").expect("a file is written");
        fs::create_dir_all(folder.join("Default").join("Cache")).expect("folders are made");
        fs::write(folder.join("Default").join("Cookies"), "ours").expect("a file is written");
    };
    drop(Profile::take(&folder, true).expect("taken"));
    fill(&folder);
    drop(Profile::take(&folder, true).expect("taken again"));
    assert_eq!(names(&folder), ["Default", "Local State", MARK]);

    // Not kept: what an earlier session left is gone before a browser starts.
    let fresh = Profile::take(&folder, false).expect("taken");
    assert_eq!(names(&folder), [MARK]);
    // And what this one stored is gone when it ends.
    fill(&folder);
    drop(fresh);
    assert_eq!(names(&folder), [MARK]);
}

/// A browser's own profile folder as it is on disk, in `root`.
pub(super) fn browsers_own(root: &Path) -> PathBuf {
    let theirs = root.join("User Data");
    fs::create_dir_all(theirs.join("Default")).expect("folders are made");
    fs::write(theirs.join("Local State"), "{}").expect("a file is written");
    fs::write(theirs.join("Default").join("Cookies"), "theirs").expect("a file is written");
    theirs
}

fn not_taken(folder: &Path) -> ErrorCode {
    let refused = Profile::take(folder, false).err();
    refused
        .unwrap_or_else(|| panic!("{} was taken", folder.display()))
        .code
}

/// The browser reads the folder's text itself. Windows drops a space or a
/// dot at the end of a name, so `User Data ` is the browser's `User Data`
/// whatever a folder of that literal name holds, and the `\\?\` spelling is
/// how such a literal folder is made.
#[test]
fn a_spelling_windows_reads_as_another_folder_is_not_taken_and_makes_none() {
    let root = scratch("spelled");
    let theirs = browsers_own(&root);
    let text = theirs.display().to_string();
    for spelled in [
        format!("{text} "),
        format!("{text}."),
        format!(r"\\?\{text} "),
        format!(r"\\?\{text}"),
        format!(r"\\.\{text}"),
        format!(r"{text}\.\Agent"),
    ] {
        assert_eq!(
            not_taken(Path::new(&spelled)),
            ErrorCode::InvalidConfig,
            "{spelled}"
        );
    }
    assert_eq!(names(&root), ["User Data"]);
    assert_eq!(names(&theirs), ["Default", "Local State"]);
    let cookies = fs::read_to_string(theirs.join("Default").join("Cookies"));
    assert_eq!(cookies.expect("the file is there"), "theirs");
}

/// Makes the junction `link`, which leads to the folder `to`. It needs no
/// right an account does not have, as a symbolic link does.
pub(super) fn junction(link: &Path, to: &Path) {
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(to)
        .output();
    assert!(made.expect("cmd runs").status.success(), "the link is made");
}

/// A link is one more spelling: the folder is judged, and the browser is
/// told it, by the path Windows has for it.
#[test]
fn the_folder_is_taken_by_the_path_windows_has_for_it() {
    let root = scratch("real");
    let first = Profile::take(&root.join("profile"), true).expect("made and taken");
    let real = first.folder.clone();
    drop(first);
    // Another case of the same path is the same folder.
    let upper = PathBuf::from(root.join("PROFILE").display().to_string().to_uppercase());
    let again = Profile::take(&upper, true).expect("it holds the mark");
    assert_eq!(again.folder, real);
    drop(again);

    let theirs = browsers_own(&root);
    let link = |name: &str, to: &Path| {
        let link = root.join(name);
        junction(&link, to);
        link
    };
    // A link to offhand's folder is that folder.
    let ours = link("to-ours", &real);
    let through = Profile::take(&ours, true).expect("it holds the mark");
    assert_eq!(through.folder, real);
    drop(through);
    // A link to a browser's own folder is that folder, and so is one into it.
    let to_theirs = link("to-theirs", &theirs);
    assert_eq!(not_taken(&to_theirs), ErrorCode::InvalidConfig);
    assert_eq!(
        not_taken(&to_theirs.join("Agent")),
        ErrorCode::InvalidConfig
    );
    assert_eq!(names(&theirs), ["Default", "Local State"]);
    for link in [ours, to_theirs] {
        fs::remove_dir(link).expect("the link is removed");
    }
}

/// Links planted in the folder are removed, at its top and below, when it
/// is emptied before a session and after one. What they lead to stays.
#[test]
fn a_link_in_the_folder_is_removed_and_what_it_leads_to_is_not() {
    let root = scratch("planted");
    let theirs = browsers_own(&root);
    let folder = root.join("profile");
    let plant = || {
        fs::create_dir_all(folder.join("Default").join("Cache")).expect("folders are made");
        junction(&folder.join("top"), &theirs);
        junction(&folder.join("Default").join("Cache").join("deep"), &theirs);
    };
    drop(Profile::take(&folder, true).expect("made and taken"));
    plant();
    let taken = Profile::take(&folder, false).expect("taken and emptied");
    assert_eq!(names(&folder), [MARK]);
    plant();
    drop(taken);
    assert_eq!(names(&folder), [MARK]);
    assert_eq!(names(&theirs), ["Default", "Local State"]);
    assert_eq!(names(&theirs.join("Default")), ["Cookies"]);
}

/// A browser sees no path past 260 and falls back to its own default
/// profile, the person's, when it cannot make the folder it was told.
#[test]
fn a_folder_past_what_a_browser_sees_is_not_taken_and_not_made() {
    let root = scratch("long");
    let long = root.join("a".repeat(PROFILE_CHARS));
    assert_eq!(not_taken(&long), ErrorCode::InvalidConfig);
    assert!(names(&root).is_empty());
}

/// A folder that was there is somebody's, even an empty one: with
/// `keep_profile` off what they put there later would be removed.
#[test]
fn a_folder_that_was_there_without_the_mark_is_not_taken() {
    let root = scratch("theirs-empty");
    let downloads = root.join("downloads");
    fs::create_dir(&downloads).expect("a folder is made");
    assert_eq!(not_taken(&downloads), ErrorCode::InvalidConfig);
    fs::write(downloads.join("invoice.pdf"), "theirs").expect("a file is written");
    assert_eq!(not_taken(&downloads), ErrorCode::InvalidConfig);
    assert_eq!(names(&downloads), ["invoice.pdf"]);
    // A folder that cannot be read fails here, at the start of a browser.
    assert_eq!(
        not_taken(&downloads.join("invoice.pdf")),
        ErrorCode::InvalidConfig
    );
}

#[test]
fn a_folder_that_cannot_be_read_is_not_said_to_hold_nothing() {
    let root = scratch("nothing");
    assert!(holds_nothing(&root).expect("it is read"));
    fs::write(root.join(MARK), "").expect("a file is written");
    assert!(holds_nothing(&root).expect("it is read"));
    // A file stands in for a folder with no right to read it.
    assert!(holds_nothing(&root.join(MARK)).is_err());
    fs::write(root.join("Cookies"), "").expect("a file is written");
    assert!(!holds_nothing(&root).expect("it is read"));
}

/// A browser that cannot use the folder it was told runs on its own
/// default profile, so a start is held to what it leaves in the folder.
#[test]
fn a_start_is_held_to_what_it_leaves_at_the_top_of_the_folder() {
    let root = scratch("used");
    let profile = Profile::take(&root.join("profile"), true).expect("made and taken");
    let none = Duration::ZERO;
    let before = profile.listing();
    assert!(before.is_empty(), "the mark is not counted");
    assert!(!profile.used(&before, none));
    // A file the browser makes as it starts.
    fs::write(profile.folder.join("lockfile"), "").expect("a file is written");
    assert!(profile.used(&before, none));
    // A kept folder holds the browser's files already: one written anew.
    let before = listing(&profile.folder);
    assert!(!written(&before, &profile.folder));
    let later = SystemTime::now() + Duration::from_secs(60);
    let file = File::options()
        .write(true)
        .open(profile.folder.join("lockfile"));
    file.and_then(|file| file.set_modified(later))
        .expect("the time is set");
    assert!(written(&before, &profile.folder));
}
