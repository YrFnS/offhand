//! One agent with several windows: each is its own until it says that it
//! has it no more, and the list names them all.

use std::fs;

use serde::Deserialize;
use serde_json::Value;

use super::fixtures::{Folder, window};
use super::{Entry, Named, Seat, State, list, stop};
use crate::error::{Error, ErrorCode};
use crate::platform::{MadeBy, WindowHandle};

const NOTES: WindowHandle = WindowHandle(103);
const MAIL: WindowHandle = WindowHandle(104);
const THIRD: WindowHandle = WindowHandle(105);

fn claim(seat: &Seat, window: WindowHandle) -> Result<(), Error> {
    seat.claim(None, window, &mut |_| Ok(Vec::new()), &mut |_| {
        MadeBy::Unknown
    })
}

/// What the first agent of `folder` says of itself.
fn says(folder: &Folder) -> Entry {
    let mut agents = list(&folder.files()).unwrap();
    agents.remove(0).says.expect("an entry that can be read")
}

fn apps(windows: &[Named]) -> Vec<&str> {
    windows.iter().map(|window| window.app.as_str()).collect()
}

#[test]
fn an_agent_keeps_each_window_it_worked_until_it_has_it_no_more() {
    let folder = Folder::new("several");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    let notes = window(103, "notepad", "notes.txt");
    let mail = window(104, "mail", "Mail");
    one.windows(&[&notes, &mail]);
    claim(&one, NOTES).unwrap();
    // It has the mail window, and has not worked it: that is free still.
    assert!(one.holds(NOTES) && !one.holds(MAIL));
    claim(&one, MAIL).unwrap();
    assert!(one.holds(NOTES) && one.holds(MAIL));
    for its in [NOTES, MAIL] {
        let refused = claim(&other, its).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("agent 1 (a)"), "{refused}");
    }
    // One of another agent is refused, by its own name, and costs it none.
    claim(&other, THIRD).unwrap();
    let third = window(105, "Some App", "Apples");
    one.windows(&[&third, &notes, &mail]);
    let refused = claim(&one, THIRD).unwrap_err().message;
    let named = "the window 105 \"Some App\" \"Apples\" is being worked by agent 2 (b)";
    assert!(refused.starts_with(named), "{refused}");
    assert!(one.holds(NOTES) && one.holds(MAIL) && !one.holds(THIRD));
    // The one it lets go of is free at once, and that one alone.
    one.windows(&[&mail]);
    assert!(!one.holds(NOTES) && one.holds(MAIL));
    claim(&other, NOTES).unwrap();
    claim(&other, MAIL).unwrap_err();
}

#[test]
fn a_window_that_goes_with_another_of_its_own_is_its_own() {
    let folder = Folder::new("several-owned");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    claim(&other, THIRD).unwrap();
    one.windows(&[&window(103, "mail", "Mail"), &window(104, "mail", "Find")]);
    let mut owned = |of| Ok(if of == NOTES { vec![MAIL] } else { Vec::new() });
    one.claim(None, NOTES, &mut owned, &mut |_| MadeBy::Unknown)
        .unwrap();
    one.claim(None, MAIL, &mut owned, &mut |_| MadeBy::Unknown)
        .unwrap();
    assert!(one.holds(NOTES) && one.holds(MAIL));
}

#[test]
fn a_stop_frees_every_window_of_the_agent() {
    let folder = Folder::new("several-stop");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    one.windows(&[&window(103, "a", "A"), &window(104, "b", "B")]);
    claim(&one, NOTES).unwrap();
    claim(&one, MAIL).unwrap();
    stop(&folder.files(), Some(1)).unwrap();
    one.rests(State::Stopped);
    assert!(!one.holds(NOTES) && !one.holds(MAIL));
    claim(&other, NOTES).unwrap();
    claim(&other, MAIL).unwrap();
}

/// What offhand read of an entry before an agent could have several
/// windows, but for the fields that are the same.
#[derive(Deserialize)]
struct Older {
    window: Option<Named>,
    #[serde(default)]
    other_window: Option<Named>,
}

#[test]
fn the_list_names_every_window_and_reads_an_older_entry() {
    let folder = Folder::new("several-list");
    let seat = folder.agent("a");
    let [first, second, third] =
        [(1, "One"), (2, "Two"), (3, "Three")].map(|(handle, app)| window(handle, app, "Apples"));
    seat.windows(&[&second, &first, &third]);
    let now = says(&folder);
    assert_eq!(now.window.unwrap().app, "Two", "the current one is first");
    assert_eq!(apps(&now.other_windows), ["One", "Three"]);
    // An older reader finds the current one.
    let file = folder.path().join("1.json");
    let text = fs::read(&file).unwrap();
    let older: Older = serde_json::from_slice(&text).unwrap();
    assert_eq!(older.window.unwrap().app, "Two");
    assert_eq!(older.other_window, None);
    // What an older offhand on both desktops wrote, and one on one.
    let mut entry: Value = serde_json::from_slice(&text).unwrap();
    let entry_map = entry.as_object_mut().unwrap();
    let mut others = entry_map.remove("other_windows").unwrap();
    fs::write(&file, serde_json::to_vec(entry_map).unwrap()).unwrap();
    assert_eq!(says(&folder).other_windows, []);
    entry_map.insert("other_window".to_owned(), others[0].take());
    fs::write(&file, serde_json::to_vec(entry_map).unwrap()).unwrap();
    assert_eq!(apps(&says(&folder).other_windows), ["One"]);
}

#[test]
fn an_entry_is_never_longer_than_what_is_read_of_it() {
    let folder = Folder::new("several-long");
    let seat = folder.agent("a");
    // Each of these takes six bytes in the file.
    let title = "\u{1}".repeat(80);
    let windows: Vec<_> = (1..=100).map(|at| window(at, &title, &title)).collect();
    seat.windows(&windows.iter().collect::<Vec<_>>());
    let file = fs::metadata(folder.path().join("1.json")).unwrap();
    assert!(file.len() <= 16 * 1024, "{}", file.len());
    let shown = says(&folder).other_windows.len();
    assert!((10..99).contains(&shown), "{shown}");
}
