//! What the shell would be given, found with nothing opened: these tests
//! call `resolve` and never `launch`. A test that opens an app for real is
//! in `tests/open.rs`.

use std::fs;
use std::panic::catch_unwind;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Missed, OpenTarget};
use windows::Win32::System::Com::{APTTYPE_MAINSTA, APTTYPE_STA, CoGetApartmentType};

use crate::open::{Launch, ShellCom, on_shell_thread, resolve, unanswered};

/// A folder of this test's own, with one file in it, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let name = format!("offhand-open-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("notes.txt"), "").unwrap();
        Self(folder)
    }

    fn path(&self) -> String {
        self.0.to_str().unwrap().to_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn folder(path: &str) -> Result<Launch, ErrorCode> {
    resolve(
        &OpenTarget::Folder(path.to_owned()),
        10,
        &Default::default(),
    )
    .map_err(|error| error.code)
}

#[test]
fn an_address_is_given_to_the_shell_as_it_is() {
    let address = "https://example.com/a?b=c";
    assert_eq!(
        resolve(
            &OpenTarget::Address(address.to_owned()),
            10,
            &Default::default()
        ),
        Ok(Launch::Address(address.to_owned()))
    );
}

#[test]
fn an_address_keeps_its_letter_case_and_the_slash_at_its_end() {
    // A folder's path is rewritten for the shell, and an address is not.
    for address in [
        "HTTPS://Example.COM/Some/Path/",
        "https://example.com/",
        "MailTo:Sam@Example.com",
        "ms-settings:Display",
    ] {
        assert_eq!(
            resolve(
                &OpenTarget::Address(address.to_owned()),
                10,
                &Default::default()
            ),
            Ok(Launch::Address(address.to_owned())),
            "{address}"
        );
    }
}

#[test]
fn a_shell_address_is_given_to_nothing() {
    for address in [
        r"shell:AppsFolder\x",
        "SHELL:startup",
        "Shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        " shell :startup",
    ] {
        let refused = resolve(
            &OpenTarget::Address(address.to_owned()),
            10,
            &Default::default(),
        )
        .unwrap_err();
        assert_eq!(refused.code, ErrorCode::Unsupported, "{address}");
    }
}

#[test]
fn a_file_address_made_by_hand_is_given_to_nothing() {
    // `OpenTarget::of` refuses these; the variant can be built without it.
    // `open` launches only what `resolve` found, so an error here is no
    // launch.
    for address in [
        r"FILE:C:\Windows\notepad.exe",
        "file:///C:/Windows/notepad.exe",
        "File:///C:/Windows",
        " file :C:/Windows",
    ] {
        let refused = resolve(
            &OpenTarget::Address(address.to_owned()),
            10,
            &Default::default(),
        )
        .unwrap_err();
        assert_eq!(refused.code, ErrorCode::Unsupported, "{address}");
    }
}

#[test]
fn an_address_made_by_hand_that_core_reads_as_none_is_given_to_nothing() {
    // `OpenTarget::of` makes none of these an address. `resolve` reads the
    // text with it again, looks at no path and opens nothing.
    for address in [
        r"https:\..\Windows",
        r"https:C:\Windows",
        r"ab:\Windows",
        "https://user@host",
        "https://exa\u{200b}mple.com",
        r"C:\Windows",
        "Notepad",
    ] {
        let refused = resolve(
            &OpenTarget::Address(address.to_owned()),
            10,
            &Default::default(),
        )
        .unwrap_err();
        assert_eq!(refused.code, ErrorCode::InvalidCommand, "{address}");
    }
}

#[test]
fn work_that_does_not_return_in_time_fails_and_says_it_may_still_open() {
    let slow = || {
        thread::sleep(Duration::from_millis(500));
        Ok(())
    };
    let error = on_shell_thread(Duration::from_millis(20), slow).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert!(error.message.contains("20 ms"), "{}", error.message);
    assert!(
        error.message.ends_with("may still open"),
        "{}",
        error.message
    );

    assert_eq!(on_shell_thread(Duration::from_secs(5), || Ok(7)), Ok(7));
}

#[test]
fn a_panic_in_the_work_is_told_as_a_fault_and_not_as_a_wait() {
    let panics = || -> Result<(), Error> { panic!("a fault of the test's own") };
    let error = on_shell_thread(Duration::from_secs(30), panics).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    let message = error.message;
    assert!(message.starts_with("a fault in offhand"), "{message}");
}

#[test]
fn a_call_that_was_not_made_says_that_nothing_was_opened() {
    let error = unanswered(Missed::Full(8), Duration::from_secs(3));
    assert_eq!(error.code, ErrorCode::Io);
    let message = error.message;
    assert!(message.contains("8 calls"), "{message}");
    assert!(message.contains("nothing was opened"), "{message}");
}

/// True when this thread has an apartment of its own, which is what
/// `ShellCom` gives it. A thread that never started COM has none, though
/// Windows may count it into the one all such threads share.
fn has_its_own_apartment() -> bool {
    let (mut kind, mut qualifier) = Default::default();
    // SAFETY: both pointers are to locals, which the call fills.
    let asked = unsafe { CoGetApartmentType(&raw mut kind, &raw mut qualifier) };
    asked.is_ok() && [APTTYPE_STA, APTTYPE_MAINSTA].contains(&kind)
}

#[test]
fn com_is_let_go_of_when_the_work_panics() {
    let on_its_own_thread = || {
        assert!(!has_its_own_apartment());
        let panicked = catch_unwind(|| {
            let _com = ShellCom::start().unwrap();
            assert!(has_its_own_apartment());
            panic!("as work on the shell thread might");
        });
        assert!(panicked.is_err());
        has_its_own_apartment()
    };
    let still_has_one = thread::spawn(on_its_own_thread).join().unwrap();
    assert!(!still_has_one);
}

#[test]
fn a_folder_that_is_there_is_given_with_no_separator_at_its_end() {
    let scratch = Scratch::new("there");
    let path = scratch.path();
    let given = Ok(Launch::Folder(path.clone()));
    assert_eq!(folder(&path), given);
    assert_eq!(folder(&format!("{path}\\")), given);
    assert_eq!(folder(&path.replace('\\', "/")), given);
    assert_eq!(folder(&format!("{path}//")), given);

    // A drive keeps its one separator: without it, it is no whole path.
    let drive = format!("{}\\", &path[..2]);
    assert_eq!(folder(&drive), Ok(Launch::Folder(drive.clone())));
    assert_eq!(folder(&drive.replace('\\', "/")), Ok(Launch::Folder(drive)));
}

#[test]
fn a_file_is_not_opened_by_its_path() {
    let scratch = Scratch::new("file");
    let file = format!("{}\\notes.txt", scratch.path());
    assert_eq!(folder(&file), Err(ErrorCode::Unsupported));
}

#[test]
fn a_folder_that_is_not_there_names_nothing() {
    let scratch = Scratch::new("missing");
    let missing = format!("{}\\nothing-here", scratch.path());
    assert_eq!(folder(&missing), Err(ErrorCode::InvalidCommand));
}

#[test]
fn a_path_that_does_not_start_at_a_drive_is_not_looked_at() {
    // `.` and `src` are there, seen from where the tests run.
    for path in [".", "src", r"\Windows", "C:", "C:Windows"] {
        assert_eq!(folder(path), Err(ErrorCode::InvalidCommand), "{path}");
    }
}
