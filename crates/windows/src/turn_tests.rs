//! Who waits for whom: starts of one program take turns, and those of two
//! programs do not.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::turn::Turn;

#[test]
fn starts_of_one_program_take_turns_and_of_another_do_not_wait() {
    let file = format!("offhand-turn-{}.exe", std::process::id());
    let first = Turn::to_start(&format!(r"C:\One\{file}")).expect("nobody else has it");
    let (says, said) = mpsc::channel();
    let same = format!(r"D:\Another\{}", file.to_uppercase());
    let waits = thread::spawn(move || {
        let turn = Turn::to_start(&same);
        says.send(turn.is_some()).expect("the test listens");
    });
    let other = thread::spawn(|| Turn::to_start(r"C:\One\another.exe").is_some());
    assert!(other.join().expect("it ran"), "another program is free");
    let early = said.recv_timeout(Duration::from_millis(300));
    assert!(early.is_err(), "the second start of one program waits");
    drop(first);
    assert_eq!(said.recv_timeout(Duration::from_secs(5)), Ok(true));
    waits.join().expect("it ran");
}
