//! Which Start menu entry `open` starts on the agent's own desktop, and
//! which program counts as running elsewhere. Nothing here starts an app, but
//! for a copy of this test program, which shows nothing.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::process::{Command, Stdio};
use std::ptr;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::OpenTarget;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{ExitProcess, FlsAlloc, FlsSetValue};

use crate::open::{Launch, apps, on_shell_thread};
use crate::own_open::{
    Entry, Program, app_name, chosen, ended, entry_among, file_name, program, runs_elsewhere,
    started, wait_for_ended,
};
use crate::program::choose;

/// Set for the copy that is the stand-in.
const STAND_IN: &str = "OFFHAND_TEST_ENDING";
/// How long the stand-in is in ending.
const SLOW: Duration = Duration::from_millis(1500);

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
        ..Entry::default()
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
        package: text("App_1.0.0.0_x64__8wekyb3d8bbwe"),
        ..Entry::default()
    };
    for read in [program, started] {
        let refused = read("App", both.clone()).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Unsupported);
    }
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

/// Not a test: what a copy of this program runs. Its end takes `SLOW`, and
/// it has its exit code from the start of it.
#[test]
#[ignore = "the stand-in another test starts"]
fn stand_in_that_is_long_in_ending() {
    unsafe extern "system" fn slow(_: *const c_void) {
        sleep(SLOW);
    }
    if std::env::var_os(STAND_IN).is_some() {
        // SAFETY: Windows calls `slow` as this process ends, since the slot
        // has a value, which nothing reads.
        unsafe {
            let slot = FlsAlloc(Some(slow));
            FlsSetValue(slot, Some(ptr::dangling())).expect("the slot is this thread's");
            ExitProcess(0);
        }
    }
}

#[test]
fn a_program_that_is_ending_does_not_run_and_is_waited_for() {
    let this = std::env::current_exe().expect("the test program has a path");
    let name = format!("offhand-ending-stand-in-{}.exe", std::process::id());
    let copy = std::env::temp_dir().join(name);
    std::fs::copy(this, &copy).expect("the program is copied");
    let mut child = Command::new(&copy)
        .args(["--ignored", "--exact"])
        .arg("own_open_tests::stand_in_that_is_long_in_ending")
        .env(STAND_IN, "1")
        .stdout(Stdio::null())
        .spawn()
        .expect("the copy starts");
    let started = Instant::now();
    while !ended(HANDLE(child.as_raw_handle())) && started.elapsed() < SLOW * 20 {
        sleep(Duration::from_millis(5));
    }
    let path = copy.to_string_lossy();
    let (begun, runs) = (Instant::now(), runs_elsewhere(&path, |_| false));
    let waited = wait_for_ended(&path, SLOW * 20).map(|()| begun.elapsed());
    child.wait().expect("it ends");
    _ = std::fs::remove_file(&copy);
    assert_eq!(runs, Ok(false));
    let waited = waited.expect("Windows lists the processes");
    assert!(waited > SLOW / 2 && waited < SLOW * 10, "{waited:?}");
}

/// This test program is running and not ending, so nothing is waited for.
#[test]
fn a_program_that_runs_is_not_waited_for() {
    let this = std::env::current_exe().expect("the test program has a path");
    let started = Instant::now();
    wait_for_ended(&this.to_string_lossy(), Duration::from_secs(30)).expect("Windows lists them");
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn only_a_classic_apps_entry_has_a_programs_file_name() {
    let entry = |target: &str, package: Option<&str>| Entry {
        target: text(target),
        arguments: text("--flag"),
        package: package.map(str::to_owned),
        id: None,
    };
    let classic = entry(r"C:\WINDOWS\system32\CharMap.EXE", None);
    assert_eq!(file_name(&classic).as_deref(), Some("charmap.exe"));
    // What `program` refuses has none, so no file name finds it.
    for other in [
        entry(r"C:\Program Files\WindowsApps\App\calc.exe", Some("App_1")),
        entry(r"C:\WINDOWS\system32\services.msc", None),
        entry(r"C:\Users", None),
        Entry::default(),
    ] {
        assert_eq!(file_name(&other), None, "{other:?}");
        assert!(program("An app", other).is_err());
    }
}

/// An entry found by its program's file name is the entry its name finds,
/// so what starts, and what is refused, is the same: here, a program that
/// already runs outside the agent's own desktop.
#[test]
fn an_entry_found_by_its_program_is_started_and_refused_as_by_its_name() {
    // This test program is running, and one entry starts it.
    let this = std::env::current_exe().expect("the test program has a path");
    let running = Entry {
        target: text(&this.to_string_lossy()),
        arguments: text("--flag"),
        ..Entry::default()
    };
    let entries = [("Character Map", Entry::default()), ("Tested", running)];
    let shown = [entries[0].0, entries[1].0];
    let file = |place: usize| file_name(&entries[place].1);
    let by_file = file(1).expect("a classic app's entry");
    assert_eq!(choose(&shown, &by_file, 10, file, |_| None), Ok(1));
    assert_eq!(choose(&shown, "tested", 10, file, |_| None), Ok(1));

    let started = program(shown[1], entries[1].1.clone()).expect("a classic app");
    assert_eq!(started.arguments, "--flag");
    assert_eq!(runs_elsewhere(&started.path, |_| false), Ok(true));
}

/// On this machine's own Start menu, the file name of a program finds the
/// entry its name finds, on both desktops' ways in. It reads the entries
/// and starts nothing.
#[test]
#[ignore = "reads the real Start menu, in English, and starts nothing"]
fn a_programs_file_name_finds_the_entry_its_name_finds_on_the_real_start_menu() {
    let found = |name: &'static str| {
        on_shell_thread(Duration::from_secs(20), move || {
            let apps = apps().expect("the Start menu lists its apps");
            let began = std::time::Instant::now();
            let chosen = chosen(&apps, name, 10);
            println!(
                "RAN: `{name}` among {} in {:?}",
                apps.len(),
                began.elapsed()
            );
            chosen
        })
    };
    let by_name = found("Character Map").expect("the Start menu has it");
    let by_file = found("charmap").expect("its program is charmap.exe");
    assert_eq!(by_file.1, by_name.1, "one entry, read the same");
    assert_eq!(by_file.0, "Character Map");
    println!("RAN: charmap is {by_file:?}");
    for (name, starts) in [
        ("winver", "no app is called"),
        ("calc", "no app is called"),
        ("cmd", "apps have the program `cmd.exe`"),
    ] {
        let refused = found(name).expect_err("it opens nothing");
        println!("RAN: {name}: {}", refused.message);
        assert_eq!(refused.code, ErrorCode::InvalidCommand, "{name}");
        assert!(refused.message.contains(starts), "{name}: {refused}");
    }
    // The person's desktop is given that entry's id list, and opens nothing
    // here: `resolve` only finds.
    let resolve = |name: &'static str| {
        let target = OpenTarget::App(name.to_owned());
        on_shell_thread(Duration::from_secs(20), move || {
            crate::open::resolve(&target, 10, &Default::default())
                .map(|launch| matches!(launch, Launch::App(_)))
        })
    };
    assert_eq!(resolve("charmap"), Ok(true));
    assert_eq!(resolve("Character Map"), Ok(true));
    assert_eq!(
        resolve("winver").unwrap_err().code,
        ErrorCode::InvalidCommand
    );
}

/// What this machine's own Start menu says of a packaged app and of a
/// classic one. It reads two entries and starts neither.
#[test]
#[ignore = "reads two entries of the real Start menu, in English, and starts nothing"]
fn the_start_menu_tells_a_packaged_app_from_a_classic_one_before_either_starts() {
    let read = |name: &'static str| {
        let read = on_shell_thread(Duration::from_secs(10), move || {
            let apps = apps().expect("the Start menu lists its apps");
            entry_among(&apps, name, 10)
        });
        read.unwrap_or_else(|error| panic!("the Start menu has {name}: {error}"))
    };
    let packaged = read("Calculator");
    println!("RAN: Calculator is {packaged:?}");
    assert!(packaged.package.is_some() && packaged.target.is_none());
    let refused = started("Calculator", packaged).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    assert!(
        said.contains("not that of an ordinary desktop program"),
        "{said}"
    );

    let classic = read("Character Map");
    println!("RAN: Character Map is {classic:?}");
    assert_eq!(classic.package, None);
    let found = started("Character Map", classic).expect("a classic app");
    assert!(found.path.to_lowercase().ends_with(r"\charmap.exe"));
}
