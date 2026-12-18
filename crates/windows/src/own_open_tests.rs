//! Which Start menu entry `open` starts on the agent's own desktop, and
//! which program counts as running elsewhere. Nothing here starts an app.

use std::time::Duration;

use offhand_core::error::ErrorCode;
use offhand_core::platform::OpenTarget;

use crate::open::on_shell_thread;
use crate::own_open::{Entry, Program, app_name, entry, program, runs_elsewhere};

fn text(text: &str) -> Option<String> {
    Some(text.to_owned())
}

/// The shell shows a folder or an address on the desktop it is on, which is
/// the person's: on the agent's own desktop neither is opened.
#[test]
fn a_folder_or_an_address_names_no_app_to_start_there() {
    let app = OpenTarget::App("Character Map".to_owned());
    assert_eq!(app_name(&app), Ok("Character Map"));
    for target in [
        OpenTarget::Folder(r"C:\Users".to_owned()),
        OpenTarget::Address("https://example.com/".to_owned()),
    ] {
        let refused = app_name(&target).expect_err("it names no app");
        assert_eq!(refused.code, ErrorCode::Unsupported, "{target:?}");
        let said = &refused.message;
        assert!(said.contains("on the agent's own desktop"), "{said}");
        assert!(said.contains("nothing was opened"), "{said}");
    }
}

#[test]
fn a_classic_app_is_its_program_file_and_the_entrys_own_arguments() {
    let plain = Entry {
        target: text(r"C:\WINDOWS\system32\charmap.exe"),
        ..Entry::default()
    };
    assert_eq!(
        program("Character Map", plain),
        Ok(Program {
            path: r"C:\WINDOWS\system32\charmap.exe".to_owned(),
            arguments: String::new(),
        })
    );
    let with_arguments = Entry {
        target: text(r"C:\Program Files\Git\git-bash.EXE"),
        arguments: text("--cd-to-home"),
        package: None,
    };
    assert_eq!(
        program("Git Bash", with_arguments),
        Ok(Program {
            path: r"C:\Program Files\Git\git-bash.EXE".to_owned(),
            arguments: "--cd-to-home".to_owned(),
        })
    );
}

#[test]
fn a_packaged_app_is_refused_and_the_message_says_why() {
    let calculator = Entry {
        package: text("Microsoft.WindowsCalculator_11.2607.0.0_x64__8wekyb3d8bbwe"),
        ..Entry::default()
    };
    let refused = program("Calculator", calculator).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("`Calculator` is a packaged app"));
    assert!(refused.message.contains("on the person's desktop"));
    assert!(refused.message.contains("nothing was started"));
}

#[test]
fn a_package_outranks_a_program_file() {
    // No entry read on a real Start menu had both; one that has is not
    // started on the word of its file.
    let both = Entry {
        target: text(r"C:\Program Files\WindowsApps\App\app.exe"),
        arguments: None,
        package: text("App_1.0.0.0_x64__8wekyb3d8bbwe"),
    };
    assert_eq!(
        program("App", both).unwrap_err().code,
        ErrorCode::Unsupported
    );
}

#[test]
fn an_entry_with_no_program_file_is_refused() {
    for target in [
        None,
        text("::{52205FD8-5DFB-447D-801A-D0B52F2E83E1}"),
        text(r"C:\Program Files\Git\ReleaseNotes.html"),
        text("exe"),
        text(""),
    ] {
        let entry = Entry {
            target: target.clone(),
            ..Entry::default()
        };
        let refused = program("File Explorer", entry).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Unsupported, "{target:?}");
        assert!(refused.message.contains("names no program file"));
    }
}

#[test]
fn a_program_runs_elsewhere_when_a_process_that_is_not_ours_runs_it() {
    // This test program is running.
    let this = std::env::current_exe().expect("the test program has a path");
    let this = this.to_string_lossy();
    assert_eq!(runs_elsewhere(&this, |_| false), Ok(true));
    // The same file name in another folder counts: one instance is one
    // instance wherever its file is.
    let name = this.rsplit('\\').next().expect("a path has a last part");
    let moved = format!(r"C:\other\{name}");
    assert_eq!(runs_elsewhere(&moved, |_| false), Ok(true));
    // A process the own desktop's job holds is not elsewhere.
    assert_eq!(runs_elsewhere(&this, |_| true), Ok(false));
    let nowhere = r"C:\nowhere\offhand-no-such-program.exe";
    assert_eq!(runs_elsewhere(nowhere, |_| false), Ok(false));
}

/// What this machine's own Start menu says of a packaged app and of a
/// classic one. It reads two entries and starts neither.
#[test]
#[ignore = "reads two entries of the real Start menu, in English, and starts nothing"]
fn the_start_menu_tells_a_packaged_app_from_a_classic_one_before_either_starts() {
    let read = |name: &'static str| {
        let read = on_shell_thread(Duration::from_secs(10), move || entry(name, 10));
        read.unwrap_or_else(|error| panic!("the Start menu has {name}: {error}"))
    };
    let packaged = read("Calculator");
    println!("RAN: Calculator is {packaged:?}");
    assert!(packaged.package.is_some() && packaged.target.is_none());
    let refused = program("Calculator", packaged).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("packaged app"), "{refused}");

    let classic = read("Character Map");
    println!("RAN: Character Map is {classic:?}");
    assert_eq!(classic.package, None);
    let found = program("Character Map", classic).expect("a classic app");
    assert!(found.path.to_lowercase().ends_with(r"\charmap.exe"));
}
