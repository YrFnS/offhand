//! One window belongs to one agent, until its session ends.

use std::fs;

use super::fixtures::{Folder, window};
use super::{Seat, State, stop};
use crate::error::{Error, ErrorCode};
use crate::platform::WindowHandle;

const NOTES: WindowHandle = WindowHandle(103);
const MAIL: WindowHandle = WindowHandle(104);

/// A claim on a desktop where no window owns another.
fn claim(seat: &Seat, window: WindowHandle) -> Result<(), Error> {
    seat.claim(window, &mut |_| Ok(Vec::new()))
}

/// The message of a claim that was refused.
fn refused(claimed: Result<(), Error>) -> String {
    let error = claimed.unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused, "{error}");
    error.message
}

#[test]
fn a_window_another_agent_works_is_refused_by_its_name() {
    let folder = Folder::new("claim");
    let (first, second) = (folder.agent("a"), folder.agent("claude-code\n"));
    claim(&second, NOTES).unwrap();
    claim(&second, NOTES).unwrap();
    first.window(Some(&window(103, "notepad", "no\"tes.txt")));
    assert_eq!(
        refused(claim(&first, NOTES)),
        "the window 103 \"notepad\" \"no\\\"tes.txt\" is being worked by agent 2 \
         (claude-code\\u{a}); nothing was run. It is free once agent 2 ends or the person stops \
         it; a session that can choose its window may work another"
    );
    assert!(!first.holds(NOTES) && second.holds(NOTES));
    // Another window of the same app is another claim.
    claim(&first, MAIL).unwrap();
    assert!(first.holds(MAIL));
    drop(second);
    // One session works one window: the one it leaves is free.
    claim(&first, NOTES).unwrap();
    assert!(!first.holds(MAIL));
    claim(&folder.agent("c"), MAIL).unwrap();
}

#[test]
fn the_windows_a_claimed_window_owns_go_with_it() {
    let folder = Folder::new("owned");
    let (first, second) = (folder.agent("a"), folder.agent("b"));
    // The mail window is a dialog of the notes window.
    let mut owned = |of: WindowHandle| match of {
        NOTES => Ok(vec![MAIL]),
        MAIL => Ok(Vec::new()),
        _ => Err(Error::new(ErrorCode::StaleRef, "gone")),
    };
    first.claim(NOTES, &mut owned).unwrap();
    assert_eq!(
        refused(second.claim(MAIL, &mut owned)),
        "the window 104 goes with the window 103, which is being worked by agent 1 (a); nothing \
         was run. It is free once agent 1 ends or the person stops it; a session that can choose \
         its window may work another"
    );
    // The other way round as well, and one that is gone owns nothing.
    first.claim(WindowHandle(9), &mut owned).unwrap();
    second.claim(MAIL, &mut owned).unwrap();
    assert!(refused(first.claim(NOTES, &mut owned)).starts_with("the window 103 goes with"));
    assert!(!first.holds(NOTES));
    // Who owns what cannot be told: not taken.
    let mut broken = |_: WindowHandle| Err(Error::new(ErrorCode::Io, "no answer"));
    let error = first.claim(NOTES, &mut broken).unwrap_err();
    assert_eq!(
        error.message,
        "nothing was run, since it cannot be told whether another agent works this window: no \
         answer"
    );
    assert!(!first.holds(NOTES));
    drop(second);
    first
        .claim(NOTES, &mut broken)
        .expect("nobody else is there to ask about");
}

#[test]
fn the_claim_of_an_agent_that_died_is_free() {
    let folder = Folder::new("crash");
    // What a process that was killed leaves: files with no lock.
    for name in ["window-103.lock", "window-103.json", "window-55.lock"] {
        fs::write(folder.path().join(name), "{\"number\":1,\"token\":1}").unwrap();
    }
    let seat = folder.agent("a");
    claim(&seat, NOTES).unwrap();
    assert!(!folder.names().contains(&"window-55.lock".to_owned()));
    drop(seat);
    assert_eq!(folder.names(), ["1.lock", "door.lock"]);
}

#[test]
fn a_stopped_agent_keeps_no_window() {
    let folder = Folder::new("stopped");
    let (idle, next) = (folder.agent("idle"), folder.agent("next"));
    claim(&idle, NOTES).unwrap();
    // Asked while a batch of its runs: it may still act.
    idle.working().unwrap();
    stop(&folder.files(), Some(1)).unwrap();
    assert!(refused(claim(&next, NOTES)).contains("agent 1 (idle)"));
    // The batch is over, and the session has not looked for a stop.
    idle.rests(State::Ready);
    claim(&next, NOTES).unwrap();
    assert!(next.holds(NOTES));
    // When it does, it leaves the window with who has it now.
    idle.rests(State::Stopped);
    assert!(!idle.holds(NOTES));
    let third = folder.agent("third");
    assert!(refused(claim(&third, NOTES)).contains("agent 2 (next)"));
    drop(idle);
    assert!(refused(claim(&third, NOTES)).contains("agent 2 (next)"));
    // One the person stopped with the key lets go when it says so.
    next.rests(State::Stopped);
    claim(&third, NOTES).unwrap();
}

#[test]
fn a_claim_that_cannot_be_decided_is_not_taken() {
    let folder = Folder::new("door");
    let seat = folder.agent("a");
    let door = folder
        .files()
        .lock(&folder.path().join("door.lock"))
        .unwrap();
    door.lock().unwrap();
    let error = claim(&seat, NOTES).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert!(
        error.message.contains(
            "cannot be told whether another agent works this window: another \
                                offhand process keeps "
        ),
        "{error}"
    );
    assert!(!seat.holds(NOTES));
    door.unlock().unwrap();
    claim(&seat, NOTES).unwrap();
}
