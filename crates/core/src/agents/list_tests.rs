//! A stop from outside reaches the session it was meant for, and no other,
//! and nobody who is there is left out.

use std::fs;

use super::entry::stop_path;
use super::fixtures::Folder;
use super::{Agent, State, list, stop, stop_one};
use crate::error::ErrorCode;

/// The numbers of `agents`.
fn numbers(agents: &[Agent]) -> Vec<u32> {
    agents.iter().map(|agent| agent.number).collect()
}

#[test]
fn a_stop_reaches_the_agent_it_names_and_stays() {
    let folder = Folder::new("one");
    let (first, second) = (folder.agent("a"), folder.agent("b"));
    let asked = stop(&folder.files(), Some(2)).unwrap();
    assert_eq!(numbers(&asked), [2]);
    assert_eq!(asked[0].says.as_ref().unwrap().client, "b");
    assert!(second.stop_asked() && !first.stop_asked());
    // The list says so before the agent does, and after whatever it says.
    second.rests(State::Ready);
    let states = || {
        let agents = list(&folder.files()).unwrap();
        agents.iter().map(|agent| agent.state).collect::<Vec<_>>()
    };
    assert_eq!(states(), [Some(State::Ready), Some(State::Stopped)]);
    // Taking the request back lifts nothing the agent has seen.
    for name in folder.names().iter().filter(|name| name.ends_with("stop")) {
        fs::remove_file(folder.path().join(name)).unwrap();
    }
    assert!(second.stop_asked());
}

#[test]
fn a_stop_does_not_reach_a_later_agent_with_the_same_number() {
    let folder = Folder::new("token");
    let old = folder.agent("old");
    let asked = stop(&folder.files(), Some(1)).unwrap();
    let token = asked[0].says.as_ref().unwrap().token;
    let request = stop_path(folder.path(), 1, token);
    assert!(old.stop_asked() && request.exists());
    drop(old);
    assert!(!request.exists(), "it goes with the session it was for");
    let new = folder.agent("new");
    // As if the request arrived only now.
    fs::write(&request, "").unwrap();
    assert_eq!((new.listed(), new.stop_asked()), (Ok(1), false));
    assert_eq!(list(&folder.files()).unwrap()[0].state, Some(State::Ready));
}

#[test]
fn all_are_stopped_and_a_number_nobody_has_is_an_error() {
    let folder = Folder::new("all");
    assert!(stop(&folder.files(), None).unwrap().is_empty());
    let agents = [folder.agent("a"), folder.agent("b"), folder.agent("c")];
    let error = stop(&folder.files(), Some(4)).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(
        error.message,
        "no agent has the number 4; `offhand agents` lists those that run"
    );
    assert!(!agents.iter().any(|agent| agent.stop_asked()));
    let asked = stop(&folder.files(), None).unwrap();
    assert_eq!(numbers(&asked), [1, 2, 3]);
    assert!(agents.iter().all(|agent| agent.stop_asked()));
}

#[test]
fn an_agent_whose_entry_is_gone_or_broken_is_listed_and_stopped() {
    let folder = Folder::new("broken");
    let agents = [folder.agent("a"), folder.agent("b"), folder.agent("c")];
    fs::remove_file(folder.path().join("2.json")).unwrap();
    fs::write(folder.path().join("3.json"), "{\"number\":3}").unwrap();
    let listed = list(&folder.files()).unwrap();
    assert_eq!(numbers(&listed), [1, 2, 3]);
    for unknown in &listed[1..] {
        assert!(unknown.says.is_none() && unknown.state.is_none());
    }
    // The name of a file says enough of each to stop it.
    assert_eq!(numbers(&stop(&folder.files(), Some(3)).unwrap()), [3]);
    let asked = agents.each_ref().map(|agent| agent.stop_asked());
    assert_eq!(asked, [false, false, true]);
    assert_eq!(numbers(&stop(&folder.files(), None).unwrap()), [1, 2, 3]);
    assert!(agents.iter().all(|agent| agent.stop_asked()));
}

#[test]
fn an_agent_that_cannot_be_asked_to_stop_is_named_and_the_others_are_stopped() {
    let folder = Folder::new("missed");
    let (first, last) = (folder.agent("a"), folder.agent("c"));
    // A process holds the number 3, and no file says anything of it.
    let lock = folder.files().lock(&folder.path().join("3.lock")).unwrap();
    lock.lock().unwrap();
    assert_eq!(numbers(&list(&folder.files()).unwrap()), [1, 2, 3]);
    let error = stop(&folder.files(), Some(3)).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    let why = "not stopped: agent 3 (nothing is known of it but its number). The stop key still \
               stops it";
    assert_eq!(error.message, why);
    let error = stop(&folder.files(), None).unwrap_err();
    assert_eq!(error.message, format!("{why}. Stopped: 1, 2"));
    assert!(first.stop_asked() && last.stop_asked());
    // Whoever held it is gone, and what is no lock is nobody's.
    lock.unlock().unwrap();
    fs::create_dir(folder.path().join("4.lock")).unwrap();
    assert_eq!(numbers(&list(&folder.files()).unwrap()), [1, 2]);
}

#[test]
fn a_stop_by_id_never_reaches_a_later_agent_with_the_number() {
    let folder = Folder::new("by-id");
    let old = folder.agent("old");
    let id = list(&folder.files()).unwrap()[0].id().unwrap();
    // It is known by the same id while its entry cannot be read.
    fs::write(folder.path().join("1.json"), "{}").unwrap();
    assert_eq!(list(&folder.files()).unwrap()[0].id().unwrap(), id);
    drop(old);
    let new = folder.agent("new");
    let error = stop_one(&folder.files(), 1, &id).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(!new.stop_asked());
    let id = list(&folder.files()).unwrap()[0].id().unwrap();
    assert!(stop_one(&folder.files(), 2, &id).is_err());
    assert_eq!(numbers(&stop_one(&folder.files(), 1, &id).unwrap()), [1]);
    assert!(new.stop_asked());
}
