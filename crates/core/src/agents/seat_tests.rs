//! An agent's number, what the list says of it, and what is left of one
//! that is gone.

use std::fs::{self, OpenOptions};

use super::fixtures::{Folder, window};
use super::{CHARS, Entry, Files, Named, Seat, State, list};
use crate::desktop::{Desktop, Desktops};
use crate::error::ErrorCode;
use crate::modes::Mode;

/// The numbers in the list of `folder`.
fn numbers(folder: &Folder) -> Vec<u32> {
    let agents = list(&folder.files()).unwrap();
    agents.iter().map(|agent| agent.number).collect()
}

/// The one agent of `folder`.
fn only(folder: &Folder) -> Entry {
    let mut agents = list(&folder.files()).unwrap();
    assert_eq!(agents.len(), 1, "{agents:?}");
    agents.remove(0).says.unwrap()
}

#[test]
fn an_agent_takes_the_lowest_free_number() {
    let folder = Folder::new("lowest");
    let (first, second, third) = (folder.agent("a"), folder.agent("b"), folder.agent("c"));
    let taken = [&first, &second, &third].map(Seat::listed);
    assert_eq!(taken, [Ok(1), Ok(2), Ok(3)]);
    drop(second);
    assert_eq!(numbers(&folder), [1, 3]);
    let next = folder.agent("d");
    assert_eq!(next.listed(), Ok(2));
    assert_eq!(numbers(&folder), [1, 2, 3]);
    drop((first, third, next));
    assert!(numbers(&folder).is_empty());
    // The locks stay, and nothing that says anything of an agent.
    assert_eq!(folder.names(), ["1.lock", "2.lock", "3.lock"]);
}

#[test]
fn the_list_says_what_an_agent_is_and_does() {
    let folder = Folder::new("says");
    let files = folder.files();
    let seat = Seat::new("mcp", Mode::Drive, Desktop::Person, move || {
        Ok(files.clone())
    });
    let new = only(&folder);
    assert_eq!((new.number, new.process), (1, std::process::id()));
    assert_eq!((new.mode, new.desktop), (Mode::Drive, Desktops::Person));
    assert_eq!((new.window, new.state), (None, State::Ready));
    assert!(new.started > 1_700_000_000, "seconds since 1970");
    seat.client("claude-code");
    seat.windows(&[&window(103, "notepad", "notes.txt")]);
    seat.working().unwrap();
    let now = only(&folder);
    assert_eq!(
        (now.client.as_str(), now.state),
        ("claude-code", State::Working)
    );
    let named = Named {
        app: "notepad".to_owned(),
        title: "notes.txt".to_owned(),
        claimed: false,
    };
    assert_eq!((now.window, now.token), (Some(named), new.token));
    seat.rests(State::Paused);
    seat.windows(&[]);
    let now = only(&folder);
    assert_eq!((now.window, now.state), (None, State::Paused));
}

#[test]
fn a_client_and_a_window_fill_no_more_than_their_line() {
    let folder = Folder::new("bounded");
    let long = "x".repeat(1_000_000);
    let seat = folder.agent(&long);
    seat.windows(&[&window(1, &long, &format!("a\n\u{202e}{long}"))]);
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
        ("2.abc.agent", ""),
        // It died between the two steps of a write: this holds a title.
        ("2.new", dead.as_str()),
        // And this is none of the list's.
        ("2.txt", ""),
    ] {
        fs::write(file(name), text).unwrap();
    }
    assert_eq!(numbers(&folder), [1]);
    let of = |number: &str| {
        let names = folder.names().into_iter();
        let mut names: Vec<String> = names.filter(|name| name.starts_with(number)).collect();
        names.retain(|name| !name.ends_with(".agent"));
        names
    };
    assert_eq!(of("1."), ["1.json", "1.lock"]);
    assert_eq!(of("2."), ["2.lock", "2.txt"]);
    assert!(!file("2.abc.agent").exists());
    // The next agent has its number, and nothing else of it: not the stop
    // it was asked for either.
    fs::write(file("2.abc.stop"), "").unwrap();
    fs::write(file("2.json"), &dead).unwrap();
    fs::write(file("2.new"), &dead).unwrap();
    let next = folder.agent("next");
    assert_eq!((next.listed(), next.stop_asked()), (Ok(2), false));
    assert_eq!(of("2."), ["2.json", "2.lock", "2.txt"]);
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
fn a_folder_that_is_no_list_says_so() {
    let folder = Folder::new("unusable");
    fs::write(folder.path().join("a-file"), "").unwrap();
    let inside = |name| list(&Files::new(folder.path().join(name), OpenOptions::new()));
    // One that is not there yet has no agents. A file is no list.
    assert!(inside("not-there").unwrap().is_empty());
    assert_eq!(inside("a-file").unwrap_err().code, ErrorCode::Io);
}
