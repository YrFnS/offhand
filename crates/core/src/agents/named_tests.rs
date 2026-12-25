//! Sessions with a name: one process at a time has it, and the next goes on.

use super::fixtures::{Folder, window};
use super::{Left, Session};
use crate::error::ErrorCode;
use crate::platform::{MadeBy, Window, WindowHandle};

const fn by(id: u32) -> MadeBy {
    MadeBy::Process { id, started: 5 }
}

/// What a session in the windows 103 and 104 leaves.
fn left(lines: usize) -> Left {
    let (mail, notes) = (window(103, "mail", "Inbox"), window(104, "notes", "n"));
    Left::new(None, &[&mail, &notes], &mut |_| by(9), lines)
}

fn named(name: &str, app: &str, in_use: bool) -> Session {
    Session {
        name: name.to_owned(),
        app: app.to_owned(),
        in_use,
    }
}

#[test]
fn the_next_process_goes_on_with_what_was_left() {
    let folder = Folder::new("named");
    let first = folder.agent("a");
    let (mut name, before) = first.takes_name("Orders-2").unwrap();
    assert_eq!((name.as_str(), before), ("orders-2", None));
    assert!(name.is("ORDERS-2"));
    name.leaves(left(7)).unwrap();

    // One process at a time has it.
    let second = folder.agent("b");
    let error = second.takes_name("orders-2").err().unwrap();
    assert_eq!(error.code, ErrorCode::Refused);
    let list = |seat: &super::Seat| seat.names(None, &mut |_| by(9)).unwrap();
    assert_eq!(list(&second), [named("orders-2", "mail", true)]);

    drop((name, first));
    assert_eq!(list(&second), [named("orders-2", "mail", false)]);
    let (_name, before) = second.takes_name("orders-2").unwrap();
    let before = before.unwrap();
    assert_eq!(before, left(7));
    assert_eq!((before.lines, before.app()), (7, "mail"));
    // No title is on the disk.
    let text = std::fs::read_to_string(folder.path().join("session-orders-2.json")).unwrap();
    assert!(!text.contains("Inbox"), "{text}");
}

#[test]
fn a_window_is_the_one_that_was_left_only_with_its_process_and_its_app() {
    let left = left(0);
    let handles = |mut made: fn(WindowHandle) -> MadeBy| left.windows(&mut made);
    let both = [103, 104].map(WindowHandle);
    assert_eq!(handles(|_| by(9)), both);
    assert_eq!(handles(|_| MadeBy::Unknown), both);
    let one_closed = |window: WindowHandle| match window.0 {
        103 => MadeBy::Gone,
        _ => by(9),
    };
    assert_eq!(handles(one_closed), both[1..]);
    assert_eq!(handles(|_| by(10)), []);
    let is = |app| left.knows(&window(103, app, "any title"));
    assert!(is("mail"));
    assert!(!is("bank"));
    let other: Window = window(105, "mail", "Inbox");
    assert!(!left.knows(&other));
}

#[test]
fn a_name_goes_with_its_windows_and_with_a_stop() {
    let folder = Folder::new("named-gone");
    let seat = folder.agent("a");
    let before = folder.names();
    let (mut name, _) = seat.takes_name("a").unwrap();
    name.leaves(left(1)).unwrap();
    // Closed, but its process may open another.
    let gone = |seat: &super::Seat| seat.names(None, &mut |_| MadeBy::Gone).unwrap();
    assert_eq!(gone(&seat), [named("a", "mail", true)]);
    drop(name);
    // Of another display nothing is known here.
    let other = seat.names(Some(3), &mut |_| MadeBy::Gone).unwrap();
    assert_eq!(other, [named("a", "mail", false)]);
    assert_eq!(gone(&seat), []);

    let (mut name, _) = seat.takes_name("b").unwrap();
    name.leaves(left(1)).unwrap();
    name.ends();
    let mut now = folder.names();
    now.retain(|file| file != "door.lock");
    assert_eq!(now, before);
}

#[test]
fn a_name_is_no_path() {
    let folder = Folder::new("named-path");
    let seat = folder.agent("a");
    let long = "a".repeat(41);
    for name in ["", "../x", "a b", "a/b", "a.b", "é", "c:x", &long] {
        let error = seat.takes_name(name).err().expect(name);
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{name}");
    }
    // Any program may write to the folder.
    for file in ["session-.lock", "session-UP.lock", "session-x.y.lock"] {
        std::fs::write(folder.path().join(file), b"").unwrap();
    }
    std::fs::write(folder.path().join("session-junk.lock"), b"").unwrap();
    std::fs::write(folder.path().join("session-junk.json"), b"{").unwrap();
    assert_eq!(seat.names(None, &mut |_| by(9)).unwrap(), []);
}
