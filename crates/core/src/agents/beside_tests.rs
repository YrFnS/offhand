//! One agent with a session on each desktop: one line in the list, one
//! stop, and a window that each of the two claims for itself.

use std::thread;

use super::fixtures::{Folder, window};
use super::{Entry, Seat, State, list, stop};
use crate::error::{Error, ErrorCode};
use crate::platform::{MadeBy, WindowHandle};

const NOTES: WindowHandle = WindowHandle(103);
const MAIL: WindowHandle = WindowHandle(104);

fn claim(seat: &Seat, window: WindowHandle) -> Result<(), Error> {
    seat.claim(None, window, &mut |_| Ok(Vec::new()), &mut |_| {
        MadeBy::Unknown
    })
}

/// The one agent of `folder`.
fn only(folder: &Folder) -> Entry {
    let mut agents = list(&folder.files()).unwrap();
    assert_eq!(agents.len(), 1, "{agents:?}");
    agents.remove(0).says.unwrap()
}

#[test]
fn two_sessions_are_one_agent_that_says_what_both_do() {
    let folder = Folder::new("beside");
    let one = folder.agent("a");
    let two = one.beside();
    assert_eq!((one.listed(), two.listed()), (Ok(1), Ok(1)));
    one.windows(&[&window(103, "notepad", "notes.txt")]);
    assert_eq!(only(&folder).other_windows, []);
    two.windows(&[&window(104, "mail", "Mail")]);
    let says = only(&folder);
    let windows = [&says.window.unwrap(), &says.other_windows[0]].map(|window| window.app.clone());
    assert_eq!(windows, ["notepad", "mail"]);
    // It works while one of the two does, whatever the other says after.
    two.working().unwrap();
    for state in [State::Ready, State::Paused, State::Stopped] {
        one.rests(state);
        assert_eq!(only(&folder).state, State::Working, "{state:?}");
    }
    two.rests(State::Ready);
    assert_eq!(only(&folder).state, State::Stopped);
    // One that ended says nothing more, and the agent lives on.
    drop(one);
    let says = only(&folder);
    assert_eq!((says.state, says.other_windows), (State::Ready, vec![]));
    assert_eq!(says.window.unwrap().app, "mail");
    drop(two);
    assert_eq!(folder.names(), ["1.lock"]);
}

#[test]
fn each_of_the_two_holds_a_window_and_one_stop_frees_both() {
    let folder = Folder::new("beside-claims");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    let two = one.beside();
    claim(&one, NOTES).unwrap();
    claim(&two, MAIL).unwrap();
    assert!(one.holds(NOTES) && two.holds(MAIL));
    assert!(!one.holds(MAIL) && !two.holds(NOTES));
    for window in [NOTES, MAIL] {
        let error = claim(&other, window).unwrap_err();
        assert_eq!(error.code, ErrorCode::Refused);
        assert!(error.message.contains("worked by agent 1 (a)"), "{error}");
    }
    // Stopped, with a batch that still runs in one of them: nothing of it
    // is free before that batch ended.
    one.working().unwrap();
    stop(&folder.files(), Some(1)).unwrap();
    assert!(one.stop_asked() && two.stop_asked());
    assert!(claim(&other, NOTES).is_err());
    assert!(claim(&other, MAIL).is_err());
    // The session that sees the end of it speaks for both.
    one.rests(State::Stopped);
    claim(&other, NOTES).unwrap();
    claim(&other, MAIL).unwrap();
}

#[test]
fn a_session_that_ended_frees_its_window_and_not_the_others() {
    let folder = Folder::new("beside-ended");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    let two = one.beside();
    claim(&one, NOTES).unwrap();
    // As a server's: its thread ends with a batch half done.
    thread::spawn(move || {
        claim(&two, MAIL).unwrap();
        two.working().unwrap();
    })
    .join()
    .unwrap();
    let agents = list(&folder.files()).unwrap();
    assert_eq!(agents[0].state, Some(State::Ready), "nothing of it runs");
    claim(&other, MAIL).unwrap();
    assert!(claim(&other, NOTES).is_err() && one.holds(NOTES));
}
