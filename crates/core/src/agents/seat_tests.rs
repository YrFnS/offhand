//! An agent's number, what the list says of it, and what is left of one
//! that is gone.

use std::fs;

use super::fixtures::{Folder, window};
use super::{CHARS, Entry, Named, Seat, State, list};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;

/// The numbers in the list of `folder`.
fn numbers(folder: &Folder) -> Vec<u32> {
    let agents = list(folder.path()).unwrap();
    agents.iter().map(|agent| agent.number).collect()
}

/// The one agent of `folder`.
fn only(folder: &Folder) -> Entry {
    let mut agents = list(folder.path()).unwrap();
    assert_eq!(agents.len(), 1, "{agents:?}");
    agents.remove(0)
}

#[test]
fn an_agent_takes_the_lowest_free_number() {
    let folder = Folder::new("lowest");
    let (first, second, third) = (folder.agent("a"), folder.agent("b"), folder.agent("c"));
    assert_eq!((first.number(), second.number(), third.number()), (1, 2, 3));
    drop(second);
    assert_eq!(numbers(&folder), [1, 3]);
    let next = folder.agent("d");
    assert_eq!(next.number(), 2);
    assert_eq!(numbers(&folder), [1, 2, 3]);
    drop((first, third, next));
    assert!(numbers(&folder).is_empty());
    // The locks stay, and nothing that says anything of an agent.
    assert_eq!(folder.files(), ["1.lock", "2.lock", "3.lock"]);
}

#[test]
fn the_list_says_what_an_agent_is_and_does() {
    let folder = Folder::new("says");
    let seat = Seat::join(folder.path(), "mcp", Mode::Drive, Desktop::Person).unwrap();
    let new = only(&folder);
    assert_eq!((new.number, new.process), (1, std::process::id()));
    assert_eq!((new.mode, new.desktop), (Mode::Drive, Desktop::Person));
    assert_eq!((new.window, new.state), (None, State::Ready));
    assert!(new.started > 1_700_000_000, "seconds since 1970");
    seat.client("claude-code");
    seat.window(Some(&window(103, "notepad", "notes.txt")));
    seat.working().unwrap();
    let now = only(&folder);
    assert_eq!(
        (now.client.as_str(), now.state),
        ("claude-code", State::Working)
    );
    let named = Named {
        app: "notepad".to_owned(),
        title: "notes.txt".to_owned(),
    };
    assert_eq!((now.window, now.token), (Some(named), new.token));
    seat.rests(State::Paused);
    seat.window(None);
    let now = only(&folder);
    assert_eq!((now.window, now.state), (None, State::Paused));
}

#[test]
fn a_client_and_a_window_fill_no_more_than_their_line() {
    let folder = Folder::new("bounded");
    let long = "x".repeat(1_000_000);
    let seat = folder.agent(&long);
    seat.window(Some(&window(1, &long, &format!("a\n\u{202e}{long}"))));
    let entry = only(&folder);
    let named = entry.window.unwrap();
    for text in [&entry.client, &named.app, &named.title] {
        // One more for the mark that it was cut.
        assert!(text.chars().count() <= CHARS + 1, "{}", text.len());
    }
    // It is held as it is, and whoever prints it escapes it.
    assert!(named.title.starts_with("a\n\u{202e}x"));
}

#[test]
fn a_dead_agent_is_left_out_and_cleared_away() {
    let folder = Folder::new("dead");
    let file = |name: &str| folder.path().join(name);
    let living = folder.agent("living");
    // What a process that was killed leaves: its files, and no lock.
    let entry = fs::read_to_string(file("1.json")).unwrap();
    let dead = entry.replace("\"number\":1", "\"number\":2");
    for (name, text) in [
        ("2.json", dead.as_str()),
        ("2.lock", ""),
        ("2.abc.stop", ""),
    ] {
        fs::write(file(name), text).unwrap();
    }
    assert_eq!(numbers(&folder), [1]);
    assert_eq!(folder.files(), ["1.json", "1.lock", "2.lock"]);
    // The next agent has its number, and nothing else of it: not the stop
    // it was asked for either.
    fs::write(file("2.abc.stop"), "").unwrap();
    fs::write(file("2.json"), dead).unwrap();
    let next = folder.agent("next");
    assert_eq!((next.number(), next.stop_asked()), (2, false));
    assert_eq!(folder.files(), ["1.json", "1.lock", "2.json", "2.lock"]);
    drop(living);
}

#[test]
fn files_that_are_no_entry_are_no_agent() {
    let folder = Folder::new("noise");
    let _seat = folder.agent("a");
    for (name, text) in [
        ("notes.json", "{}"),
        ("7.json", "{\"number\":7}"),
        ("8.json", "not json"),
        ("-1.json", "{}"),
        ("9.new", "half of one"),
    ] {
        fs::write(folder.path().join(name), text).unwrap();
    }
    assert_eq!(numbers(&folder), [1]);
}

#[test]
fn a_folder_that_cannot_be_used_is_an_error_that_names_it() {
    let folder = Folder::new("unusable");
    let file = folder.path().join("a-file");
    fs::write(&file, "").unwrap();
    for unusable in [file.clone(), folder.path().join("not-there")] {
        let joined = Seat::join(&unusable, "a", Mode::Background, Desktop::Own);
        let error = joined.err().expect("no list can be kept there");
        assert_eq!(error.code, ErrorCode::Io);
        let name = unusable.file_name().unwrap().to_str().unwrap();
        assert!(error.message.contains(name), "{}", error.message);
    }
    // One that is not there yet has no agents. A file is no list.
    assert!(list(&folder.path().join("not-there")).unwrap().is_empty());
    assert_eq!(list(&file).unwrap_err().code, ErrorCode::Io);
}

#[test]
fn an_agent_whose_list_is_gone_knows_that_nobody_sees_it() {
    let folder = Folder::new("gone");
    let seat = folder.agent("a");
    assert!(seat.listed());
    let entry = folder.path().join("1.json");
    fs::remove_file(&entry).unwrap();
    // In the way of the new entry, as a file nobody may write would be.
    fs::create_dir(folder.path().join("1.new")).unwrap();
    seat.rests(State::Paused);
    assert!(!seat.listed() && !entry.exists());
    fs::remove_dir(folder.path().join("1.new")).unwrap();
    seat.rests(State::Ready);
    assert!(seat.listed(), "the next one that works puts it back");
    assert_eq!(only(&folder).state, State::Ready);
}
