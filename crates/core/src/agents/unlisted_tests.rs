//! An agent that is not in the list, or cannot say there what it does, and
//! files that some other program put in the folder.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread;
use std::time::Duration;

use super::fixtures::{Folder, window};
use super::{Files, Seat, State, list, stop};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{MadeBy, WindowHandle};

const NOTES: WindowHandle = WindowHandle(103);

/// What `working` answers when `failed` is what went wrong.
fn assert_refused(told: Result<(), Error>, failed: &str) {
    let error = told.unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused, "{error}");
    let start = "nothing was run, since this session is not in the list of agents: ";
    assert!(error.message.starts_with(start), "{error}");
    let (_, why) = error
        .message
        .split_once(" when it fails too, tell the person. What failed: ")
        .unwrap();
    assert!(why.starts_with(failed), "{error}");
}

fn claim(seat: &Seat, window: WindowHandle) -> Result<(), Error> {
    seat.claim(None, window, &mut |_| Ok(Vec::new()), &mut |_| {
        MadeBy::Unknown
    })
}

/// Something in the way of the file `name`, that no program can write over.
fn block(folder: &Folder, name: &str) -> impl FnOnce() + use<> {
    let path = folder.path().join(name);
    fs::create_dir(&path).unwrap();
    move || fs::remove_dir(path).unwrap()
}

#[test]
fn one_that_cannot_get_in_is_refused_until_it_can() {
    let folder = Folder::new("outside");
    let (open, files) = (Arc::new(AtomicBool::new(false)), folder.files());
    let gate = open.clone();
    let seat = Seat::new("a", Mode::Background, Desktop::Own, move || {
        let shut = Error::new(ErrorCode::Io, "making the folder x: no");
        if gate.load(SeqCst) {
            Ok(files.clone())
        } else {
            Err(shut)
        }
    });
    assert_eq!(
        seat.listed().unwrap_err().message,
        "making the folder x: no"
    );
    assert_refused(seat.working(), "making the folder x: no");
    assert!(claim(&seat, NOTES).is_err() && !seat.stop_asked());
    // What it is told meanwhile is not lost.
    seat.client("claude-code");
    seat.windows(&[&window(103, "notepad", "notes.txt")]);
    assert!(folder.names().is_empty());
    open.store(true, SeqCst);
    seat.working().unwrap();
    assert_eq!(seat.listed(), Ok(1));
    let says = list(&folder.files()).unwrap().remove(0).says.unwrap();
    assert_eq!(
        (says.client.as_str(), says.state),
        ("claude-code", State::Working)
    );
    assert_eq!(says.window.unwrap().title, "notes.txt");
    claim(&seat, NOTES).unwrap();
}

#[test]
fn a_folder_that_cannot_be_used_is_named() {
    let folder = Folder::new("unusable-seat");
    let file = folder.path().join("a-file");
    fs::write(&file, "").unwrap();
    for unusable in [file, folder.path().join("not-there")] {
        let files = Files::new(unusable.clone(), fs::OpenOptions::new());
        let seat = Seat::new("a", Mode::Drive, Desktop::Person, move || Ok(files.clone()));
        let first = Path::new(&unusable).join("1.lock");
        assert_refused(seat.working(), &format!("opening {}: ", first.display()));
    }
}

#[test]
fn an_entry_that_cannot_be_written_refuses_a_batch_and_the_agent_can_still_be_stopped() {
    let folder = Folder::new("unwritten");
    let seat = folder.agent("a");
    let clear = block(&folder, "1.new");
    assert_refused(
        seat.working(),
        &format!("writing to {}: ", folder.path().display()),
    );
    assert!(seat.listed().is_err());
    // The list has it as it was: it runs nothing.
    let listed = list(&folder.files()).unwrap();
    assert_eq!(listed[0].state, Some(State::Ready));
    clear();
    seat.working().unwrap();
    assert_eq!(seat.listed(), Ok(1));
}

#[test]
fn an_agent_that_never_got_to_say_anything_can_be_stopped() {
    let folder = Folder::new("silent");
    let seat = folder.agent("a");
    fs::remove_file(folder.path().join("1.json")).unwrap();
    let clear = block(&folder, "1.json");
    assert!(seat.working().is_err());
    assert_eq!(stop(&folder.files(), None).unwrap()[0].number, 1);
    assert!(seat.stop_asked());
    clear();
}

#[test]
fn a_file_held_for_a_while_costs_time_and_no_batch() {
    let folder = Folder::new("held");
    let seat = folder.agent("a");
    let clear = block(&folder, "1.new");
    thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(30));
            clear();
        });
        seat.working().unwrap();
    });
    assert_eq!(
        list(&folder.files()).unwrap()[0].state,
        Some(State::Working)
    );
}

#[test]
fn a_bad_name_in_the_folder_costs_its_own_window_and_no_other() {
    let folder = Folder::new("bad-names");
    let seat = folder.agent("a");
    let (dialog, other) = (WindowHandle(7), WindowHandle(9));
    // The window 7 is a dialog of the notes window.
    let claim = |window| {
        seat.claim(
            None,
            window,
            &mut |of| {
                Ok(if of == NOTES {
                    vec![dialog]
                } else {
                    Vec::new()
                })
            },
            &mut |_| MadeBy::Unknown,
        )
    };
    // A directory is no claim, and nobody can make one of it.
    let clear = block(&folder, "window-7.lock");
    claim(NOTES).unwrap();
    assert!(claim(dialog).is_err());
    clear();
    // Nor is what a dead agent left, also when it cannot be removed.
    let lock = folder.path().join("window-7.lock");
    fs::write(&lock, "").unwrap();
    let clear = block(&folder, "window-7.json");
    claim(NOTES).unwrap();
    clear();
    // A file that cannot be opened may be one.
    fs::write(&lock, "").unwrap();
    let mut rights = fs::metadata(&lock).unwrap().permissions();
    rights.set_readonly(true);
    fs::set_permissions(&lock, rights).unwrap();
    if fs::OpenOptions::new().write(true).open(&lock).is_ok() {
        return; // Rights do not bind this user.
    }
    claim(other).unwrap();
    let error = claim(NOTES).unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused, "{error}");
    assert!(
        error
            .message
            .contains("goes with the window 7, which is being worked by another")
    );
}
