//! A stop from outside reaches the session it was meant for, and no other.

use super::fixtures::Folder;
use super::{State, list, stop};
use crate::error::ErrorCode;

#[test]
fn a_stop_reaches_the_agent_it_names_and_stays() {
    let folder = Folder::new("one");
    let (first, second) = (folder.agent("a"), folder.agent("b"));
    let asked = stop(folder.path(), Some(2)).unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].number, asked[0].client.as_str()), (2, "b"));
    assert!(second.stop_asked() && !first.stop_asked());
    // The list says so before the agent does, and after whatever it says.
    second.rests(State::Ready);
    let states = || {
        let agents = list(folder.path()).unwrap();
        agents.iter().map(|agent| agent.state).collect::<Vec<_>>()
    };
    assert_eq!(states(), [State::Ready, State::Stopped]);
    // Taking the request back lifts nothing the agent has seen.
    for name in folder.files().iter().filter(|name| name.ends_with("stop")) {
        std::fs::remove_file(folder.path().join(name)).unwrap();
    }
    assert!(second.stop_asked());
}

#[test]
fn a_stop_does_not_reach_a_later_agent_with_the_same_number() {
    let folder = Folder::new("token");
    let old = folder.agent("old");
    let asked = stop(folder.path(), Some(1)).unwrap();
    let request = asked[0].stop_path(folder.path());
    assert!(old.stop_asked() && request.exists());
    drop(old);
    assert!(!request.exists(), "it goes with the session it was for");
    let new = folder.agent("new");
    // As if the request arrived only now.
    std::fs::write(&request, "").unwrap();
    assert_eq!((new.number(), new.stop_asked()), (1, false));
    assert_eq!(list(folder.path()).unwrap()[0].state, State::Ready);
}

#[test]
fn all_are_stopped_and_a_number_nobody_has_is_an_error() {
    let folder = Folder::new("all");
    assert!(stop(folder.path(), None).unwrap().is_empty());
    let agents = [folder.agent("a"), folder.agent("b"), folder.agent("c")];
    let error = stop(folder.path(), Some(4)).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(
        error.message,
        "no agent has the number 4; `offhand agents` lists those that run"
    );
    assert!(!agents.iter().any(|agent| agent.stop_asked()));
    let asked = stop(folder.path(), None).unwrap();
    let numbers: Vec<u32> = asked.iter().map(|agent| agent.number).collect();
    assert_eq!(numbers, [1, 2, 3]);
    assert!(agents.iter().all(|agent| agent.stop_asked()));
}
