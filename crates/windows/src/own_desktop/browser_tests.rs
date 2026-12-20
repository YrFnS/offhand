//! What the browser of the agent's own desktop is started with, which
//! address it is given, which folder it may run on, and when it is started
//! beside one that runs elsewhere. Nothing here starts a browser.

use std::fs;
use std::path::{Path, PathBuf};

use offhand_core::config::{Browser, MARK, SIGNED_OUT};
use offhand_core::error::{Error, ErrorCode};

use super::browser::{Instances, Profile, apart, arguments, first_program, web_address};
use crate::own_open::Entry;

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
    let folder = format!("offhand-own-browser-unit-{}-{name}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the temporary folder is made");
    Scratch(folder)
}

fn names(folder: &Path) -> Vec<String> {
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
fn only_a_web_address_is_given_to_the_browser() {
    for address in ["https://example.com/", "http://example.com/a?b=c#d"] {
        assert_eq!(web_address(address), Ok(address.to_owned()));
    }
    for (other, code) in [
        ("mailto:sam@example.com", ErrorCode::Unsupported),
        ("ftp://example.com/", ErrorCode::Unsupported),
        ("ms-settings:display", ErrorCode::Unsupported),
        ("file:///C:/Users/me/page.html", ErrorCode::Unsupported),
        ("shell:AppsFolder", ErrorCode::Unsupported),
        (r"C:\Users", ErrorCode::Unsupported),
        ("Notepad", ErrorCode::Unsupported),
        // What could add an argument to the command line is no address.
        (
            "https://example.com/ --user-data-dir=C:/x",
            ErrorCode::InvalidCommand,
        ),
        (
            "https://example.com/\" --no-sandbox",
            ErrorCode::InvalidCommand,
        ),
        ("https://exam ple.com/", ErrorCode::InvalidCommand),
    ] {
        let refused = web_address(other).expect_err(other);
        assert_eq!(refused.code, code, "{other}: {refused}");
    }
}

#[test]
fn the_command_line_is_the_folder_offhands_flags_the_files_and_then_the_address() {
    let settings = Browser {
        flags: vec!["--lang=en-US".to_owned()],
        ..Browser::default()
    };
    let folder = Path::new(r"C:\Users\Sam Doe\AppData\Local\offhand\browser");
    let line = arguments(folder, settings.flags(), "https://example.com/?a=1&b=2");
    assert_eq!(
        line,
        "--user-data-dir=\"C:\\Users\\Sam Doe\\AppData\\Local\\offhand\\browser\" \
         --no-first-run --disable-features=msImplicitSignin --disable-sync \
         --disable-extensions --lang=en-US -- https://example.com/?a=1&b=2"
    );
    // The flags that keep the profile signed out are there with no setting.
    let plain = arguments(folder, Browser::default().flags(), "https://example.com/");
    assert!(
        SIGNED_OUT.iter().all(|flag| plain.contains(flag)),
        "{plain}"
    );
    // A `\` at the folder's end would take the closing quote for its own.
    let slashed = arguments(
        Path::new("C:\\profile\\"),
        [].into_iter(),
        "http://a.example",
    );
    assert_eq!(
        slashed,
        "--user-data-dir=\"C:\\profile\" -- http://a.example"
    );
}

#[test]
fn the_browser_is_the_first_named_app_that_is_a_classic_one_here() {
    let read = |name: &str| -> Result<Entry, Error> {
        let program = |path: &str| Entry {
            target: Some(path.to_owned()),
            // A Start menu entry's own arguments are not the browser's.
            arguments: Some("--profile-directory=Default".to_owned()),
            package: None,
        };
        match name {
            "Packaged" => Ok(Entry {
                package: Some("Browser_1.0.0.0_x64__8wekyb3d8bbwe".to_owned()),
                ..Entry::default()
            }),
            "A page" => Ok(program(r"C:\Program Files\Browser\readme.html")),
            "Second" => Ok(program(r"C:\Program Files\Second\second.exe")),
            "Third" => Ok(program(r"C:\Program Files\Third\third.exe")),
            _ => Err(Error::new(
                ErrorCode::InvalidCommand,
                "no app is called that",
            )),
        }
    };
    let wanted = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.to_owned()).collect() };
    let all = wanted(&["Missing", "Packaged", "A page", "Second", "Third"]);
    let found = first_program(&all, read);
    assert_eq!(found, Ok(r"C:\Program Files\Second\second.exe".to_owned()));

    for none in [wanted(&["Missing", "Packaged", "A page"]), wanted(&[])] {
        let refused = first_program(&none, read).expect_err("none is a classic app");
        assert_eq!(refused.code, ErrorCode::Unsupported);
        assert!(refused.message.contains("browser.apps"), "{refused}");
        assert!(refused.message.contains("nothing was opened"), "{refused}");
    }
}

/// The refusal of a program that already runs elsewhere is lifted only for
/// one that shows it keeps an instance apart for each profile folder, and
/// only while none of those is on offhand's folder.
#[test]
fn a_browser_that_runs_elsewhere_is_joined_only_when_it_keeps_its_folders_apart() {
    let program = r"C:\Program Files\Browser\browser.exe";
    let apart_from = |per_folder, on_ours| {
        apart(
            program,
            Instances {
                per_folder,
                on_ours,
            },
        )
    };
    assert_eq!(apart_from(true, false), Ok(()));
    for (per_folder, on_ours, why) in [
        (
            false,
            false,
            "does not show that it keeps an instance apart",
        ),
        (false, true, "does not show that it keeps an instance apart"),
        (true, true, "runs on offhand's own profile folder"),
    ] {
        let refused = apart_from(per_folder, on_ours).expect_err("it is not started");
        assert_eq!(refused.code, ErrorCode::Refused);
        let said = &refused.message;
        assert!(said.contains(why), "{said}");
        assert!(said.contains("already running outside the agent's own desktop"));
        assert!(said.ends_with("nothing was started"), "{said}");
    }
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

/// The look at the person's desktop for a browser's one-instance windows:
/// no process is asked about, and no window is named for this folder.
#[test]
fn no_process_and_a_folder_no_browser_runs_on_show_nothing() {
    let folder = Path::new(r"C:\nowhere\offhand-no-such-profile-folder");
    let seen = super::browser::instances(&[], folder);
    assert_eq!(
        seen,
        Instances {
            per_folder: false,
            on_ours: false
        }
    );
}
