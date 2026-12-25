//! The stop key by turns: whose press it is to be, and what the file of the
//! latest presses may hold.

use std::fs;
use std::thread::sleep;
use std::time::Duration;

use super::Turn;
use super::fixtures::Folder;

const LONG: Duration = Duration::from_secs(600);

fn noted(turn: &Turn) -> u64 {
    match turn {
        Turn::Now(noted) => *noted,
        Turn::Alone | Turn::Later(_) | Turn::Never => panic!("{turn:?}"),
    }
}

#[test]
fn an_agent_that_is_alone_takes_no_turns_and_writes_nothing() {
    let folder = Folder::new("turns-alone");
    let one = folder.agent("a");
    let other = folder.agent("b");
    drop(other);
    for most in [0, 1] {
        assert_eq!(one.turn(most, LONG).unwrap(), Turn::Alone);
    }
    assert!(!folder.names().contains(&"stop-key.json".to_owned()));
}

#[test]
fn all_agents_together_press_no_more_than_most_times() {
    let folder = Folder::new("turns-most");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    assert_eq!(one.turn(0, LONG).unwrap(), Turn::Never);
    noted(&one.turn(2, LONG).unwrap());
    noted(&other.turn(2, LONG).unwrap());
    for seat in [&one, &other] {
        let Turn::Later(left) = seat.turn(2, LONG).unwrap() else {
            panic!("a third press would be a stop");
        };
        assert!(left > LONG / 2 && left <= LONG + Duration::from_millis(1));
    }
}

#[test]
fn a_press_counts_from_when_it_was_made() {
    let folder = Folder::new("turns-made");
    let (one, other) = (folder.agent("a"), folder.agent("b"));
    // Long enough that a computer with much to do between two lines of this
    // test is still told apart from a press that counts from the question.
    let within = Duration::from_secs(2);
    let asked = noted(&one.turn(1, within).unwrap());
    // The checks between the turn and the press take their time.
    sleep(Duration::from_millis(1200));
    one.turned(asked);
    let Turn::Later(left) = other.turn(1, within).unwrap() else {
        panic!("it was pressed just now");
    };
    assert!(left > Duration::from_millis(800), "{left:?}");
    sleep(left);
    noted(&other.turn(1, within).unwrap());
}

#[test]
fn what_the_file_holds_keeps_no_agent_for_good() {
    let folder = Folder::new("turns-file");
    let (one, _other) = (folder.agent("a"), folder.agent("b"));
    let file = folder.path().join("stop-key.json");
    fs::write(&file, "no moments").unwrap();
    noted(&one.turn(1, LONG).unwrap());
    // A clock that was set back: the moment to come counts as now, once.
    fs::write(&file, format!("[{}]", u64::MAX)).unwrap();
    let within = Duration::from_millis(50);
    let Turn::Later(left) = one.turn(1, within).unwrap() else {
        panic!("it counts as now");
    };
    sleep(left);
    noted(&one.turn(1, within).unwrap());
}
