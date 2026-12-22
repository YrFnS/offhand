//! Which running copies of a program refuse a second start on the agent's
//! own desktop, and what becomes of one that ran and showed no window.
//!
//! The test that makes desktops is ignored by default; run it by hand with
//! `cargo test -p offhand-windows --lib own_open::beside -- --ignored --nocapture`.
//! The program it starts is a copy of this test program, which has no window.

use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;

use super::beside::{PLACED, Running, Start, another_agents, judged, not_agents};
use super::{Program, start};
use crate::own_desktop::OwnDesktop;

/// How the file of the copy that waits is called, before the process id.
const WAITS: &str = "offhand-beside-stand-in-";

const AGENTS: Running = Running {
    id: 1,
    agents: true,
    on_the_persons: false,
};
/// One that has just started, or the person's own with no window.
const UNPLACED: Running = Running {
    id: 1,
    agents: false,
    on_the_persons: false,
};
const PERSONS: Running = Running {
    id: 1,
    agents: false,
    on_the_persons: true,
};
/// One in an agent's job with a window on the person's desktop.
const ON_BOTH: Running = Running {
    id: 1,
    agents: true,
    on_the_persons: true,
};

#[test]
fn only_copies_that_are_all_on_agents_desktops_let_a_second_one_start() {
    for copies in [&[AGENTS][..], &[AGENTS, AGENTS]] {
        assert_eq!(judged(copies), Start::Beside, "{copies:?}");
    }
    for copies in [&[UNPLACED][..], &[AGENTS, UNPLACED], &[UNPLACED, AGENTS]] {
        assert_eq!(judged(copies), Start::Unplaced, "{copies:?}");
    }
    for copies in [
        &[PERSONS][..],
        &[ON_BOTH],
        &[AGENTS, PERSONS],
        &[UNPLACED, PERSONS],
        &[AGENTS, UNPLACED, ON_BOTH],
    ] {
        assert_eq!(judged(copies), Start::Refused, "{copies:?}");
    }
}

/// Not a test: what a copy of this program runs, until it is ended.
#[test]
#[ignore = "the stand-in another test starts"]
fn stand_in_that_waits_with_no_window() {
    let this = std::env::current_exe().expect("this program has a path");
    let file = this.file_name().expect("it is a file").to_string_lossy();
    if file.starts_with(WAITS) {
        sleep(Duration::from_secs(60));
    }
}

/// Not a test: what a copy runs that ends at once, as an app does that has
/// handed over to another.
#[test]
#[ignore = "the stand-in another test starts"]
const fn stand_in_that_ends_at_once() {}

/// What starts the stand-in `test` of the copy of this program at `copy`.
fn stand_in(copy: &Path, test: &str) -> Program {
    Program {
        path: copy.to_string_lossy().into_owned(),
        arguments: format!("--ignored --exact own_open::beside_tests::{test}"),
    }
}

#[test]
#[ignore = "makes two desktops of offhand's own, and starts copies of this test program there and one on the person's desktop, none with a window"]
fn beside_another_agents_copy_a_slow_app_opens_one_that_hands_over_says_so_and_an_unknown_one_waits()
 {
    let this = std::env::current_exe().expect("this program has a path");
    let copy = std::env::temp_dir().join(format!("{WAITS}{}.exe", std::process::id()));
    std::fs::copy(this, &copy).expect("the program is copied");
    let slow = stand_in(&copy, "stand_in_that_waits_with_no_window");
    let hands_over = stand_in(&copy, "stand_in_that_ends_at_once");
    // What `limits.request_millis` is unless a file changes it.
    let wait = Duration::from_secs(3);
    let (one, two) = (
        OwnDesktop::make().expect("a desktop is made"),
        OwnDesktop::make().expect("a second desktop is made"),
    );
    let seen = |own| another_agents(own, &slow.path, wait).map_err(|error| error.code);
    let others = |own| not_agents(own, &slow.path, wait).map(|ids| ids.len());

    assert_eq!(seen(&two), Ok(false), "it runs nowhere");
    start(&one, "Stand-in", &slow, wait).expect("nothing is in the way of the first");
    assert_eq!(seen(&one), Ok(false), "its own copy does not count");
    assert_eq!(seen(&two), Ok(true), "that one is another agent's");
    assert_eq!(others(&two), Ok(0), "so it is none of the person's");

    // One that ends with no window, while the other agent has it open.
    let handed = start(&two, "Stand-in", &hands_over, wait).expect_err("it ended");
    println!("RAN: {}", handed.message);
    assert_eq!(handed.code, ErrorCode::Refused);
    for part in [
        "was started and has ended",
        "Another agent has it open",
        "probably handed over",
        "`observe`",
        "do not open it again",
        "use another app, or wait until the other agent has ended",
    ] {
        assert!(handed.message.contains(part), "{part}: {handed}");
    }

    // One that runs and shows no window in that time: slow, and no error.
    let began = Instant::now();
    assert_eq!(start(&two, "Stand-in", &slow, wait), Ok(()));
    assert!(began.elapsed() >= wait, "a window was waited for");

    // A copy that no offhand started, beside those two. Another offhand
    // could be about to put it in its job, so it is given `PLACED`.
    let mut outside = Command::new(&copy)
        .args(slow.arguments.split(' '))
        .stdout(Stdio::null())
        .spawn()
        .expect("the copy starts");
    let began = Instant::now();
    let refused = start(&two, "Stand-in", &slow, wait);
    let took = began.elapsed();
    let counted = others(&two);
    _ = outside.kill();
    _ = outside.wait();
    let refused = refused.expect_err("where that one belongs is not known");
    println!("RAN: after {took:?}: {}", refused.message);
    assert!(took >= PLACED, "it was looked at again: {took:?}");
    assert_eq!(refused.code, ErrorCode::Refused);
    let nothing = refused.message.contains("so nothing was started");
    assert!(nothing, "{refused}");
    assert_eq!(counted, Ok(1), "it may be the person's, the others are not");
    assert_eq!(seen(&two), Ok(true), "with that one gone the way is free");

    // The last made goes first: each puts this thread back where it was.
    drop(two);
    drop(one);
    for _ in 0..50 {
        if std::fs::remove_file(&copy).is_ok() {
            return;
        }
        sleep(Duration::from_millis(100));
    }
    panic!("a copy outlived its desktop: {}", copy.display());
}
