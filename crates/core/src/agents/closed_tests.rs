//! A claim on a window that closed, whose handle a new window may have, and
//! what the list says of who holds a claim.

use super::fixtures::{Folder, window};
use super::{Seat, list};
use crate::error::Error;
use crate::platform::{MadeBy, WindowHandle};

const NOTES: WindowHandle = WindowHandle(103);
const MAIL: WindowHandle = WindowHandle(104);

const fn process(id: u32) -> MadeBy {
    MadeBy::Process { id, started: 5 }
}

/// A claim while the notes window is of the process `notes`, or gone, and
/// the mail window of another.
fn claim(seat: &Seat, window: WindowHandle, notes: MadeBy) -> Result<(), Error> {
    let mut made_by = |of| if of == NOTES { notes } else { process(9) };
    seat.claim(None, window, &mut |_| Ok(Vec::new()), &mut made_by)
}

#[test]
fn a_new_window_with_the_handle_of_a_claimed_one_is_free() {
    let folder = Folder::new("closed-reused");
    let (idle, next) = (folder.agent("idle"), folder.agent("next"));
    claim(&idle, NOTES, process(1)).unwrap();
    for same in [process(1), MadeBy::Unknown] {
        claim(&next, NOTES, same).unwrap_err();
    }
    // The first agent never looked again, and its window closed.
    claim(&next, NOTES, process(2)).unwrap();
    assert!(next.holds(NOTES));
    // It takes nothing with it when it does, or ends.
    idle.windows(&[]);
    let third = folder.agent("third");
    let refused = claim(&third, NOTES, process(2)).unwrap_err();
    assert!(refused.message.contains("agent 2 (next)"), "{refused}");
    drop(idle);
    claim(&third, NOTES, process(2)).unwrap_err();
}

#[test]
fn the_claim_on_a_window_that_is_gone_goes_when_any_agent_claims_one() {
    let folder = Folder::new("closed-gone");
    let (idle, next) = (folder.agent("idle"), folder.agent("next"));
    claim(&idle, NOTES, process(1)).unwrap();
    let held = "window-103.lock".to_owned();
    claim(&next, MAIL, process(1)).unwrap();
    assert!(folder.names().contains(&held));
    next.windows(&[]);
    claim(&next, MAIL, MadeBy::Gone).unwrap();
    assert!(!folder.names().contains(&held));
    // A new window that nobody can tell from it has the handle by now.
    claim(&next, NOTES, MadeBy::Unknown).unwrap();
}

#[test]
fn an_agents_own_claim_on_a_closed_window_is_not_one_on_the_new_one() {
    let folder = Folder::new("closed-own");
    let (first, next) = (folder.agent("a"), folder.agent("b"));
    claim(&first, NOTES, process(1)).unwrap();
    claim(&next, NOTES, process(2)).unwrap();
    claim(&first, NOTES, process(2)).unwrap_err();
    assert!(!first.holds(NOTES) && next.holds(NOTES));
}

#[test]
fn the_list_says_which_agent_holds_the_claim() {
    let folder = Folder::new("closed-list");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    let notes = window(103, "notepad", "notes.txt");
    let mail = window(104, "mail", "Mail");
    one.windows(&[&notes, &mail]);
    other.windows(&[&mail, &notes]);
    claim(&one, NOTES, process(1)).unwrap();
    claim(&other, MAIL, process(1)).unwrap();
    let claimed = || {
        let agents = list(&folder.files()).unwrap();
        let says = agents.into_iter().map(|agent| agent.says.unwrap());
        says.map(|says| (says.window.unwrap().claimed, says.other_windows[0].claimed))
            .collect::<Vec<_>>()
    };
    assert_eq!(claimed(), [(true, false), (true, false)]);
    // The one it goes on without is claimed no more once it has it again.
    one.windows(&[&mail]);
    one.windows(&[&mail, &notes]);
    assert_eq!(claimed(), [(false, false), (true, false)]);
}
