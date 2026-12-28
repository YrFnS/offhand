//! What a drag of drive mode posts at its end, and where it rests.

use std::time::Duration;

use super::drag::{ANSWERS, BEGINS, events, rest};
use super::fixtures::{tree_with, window};
use super::travel_tests::{LEFT_DOWN, LEFT_UP, fake, posted, run_at, to};
use crate::error::ErrorCode;
use crate::platform::{InputEvent, Window};

#[test]
fn the_end_is_reached_in_three_moves_from_the_side_of_the_start() {
    let ends = |from: (i32, i32), end: (i32, i32)| {
        let posted = events(to(from.0, from.1), to(end.0, end.1));
        assert_eq!(posted.len(), 6, "{from:?} to {end:?}");
        assert_eq!(posted[..2], [to(from.0, from.1), LEFT_DOWN]);
        assert_eq!(posted[4..], [to(end.0, end.1), LEFT_UP]);
        [posted[2].clone(), posted[3].clone()]
    };
    assert_eq!(ends((140, 210), (240, 210)), [to(238, 210), to(239, 210)]);
    assert_eq!(
        ends((140, 210), (-250, 350)),
        [to(-248, 348), to(-249, 349)]
    );
    assert_eq!(ends((0, 300), (0, 100)), [to(0, 102), to(0, 101)]);
    // A start that is nearer is not passed: the pointer stays on it.
    assert_eq!(ends((5, 5), (6, 5)), [to(5, 5), to(5, 5)]);
    assert_eq!(ends((7, 7), (7, 7)), [to(7, 7), to(7, 7)]);
    // The ends of what a number holds.
    let far = ends((i32::MIN, 0), (i32::MAX, 0));
    assert_eq!(far, [to(i32::MAX - 2, 0), to(i32::MAX - 1, 0)]);
}

#[test]
fn only_the_last_two_moves_and_the_release_are_rested_before() {
    let rests: Vec<_> = (1..=7).rev().map(rest).collect();
    let (begins, answers) = (Some(BEGINS), Some(ANSWERS));
    assert_eq!(rests, [None, None, None, None, begins, answers, answers]);
}

/// What `drag #2 #3` has posted, at `speed`, when the session's window
/// leaves the front once the line has rested for `after`: the events before
/// that, and the button let go.
fn posted_until(speed: u32, after: Duration) -> Vec<InputEvent> {
    let mut fake = fake();
    let behind = Window {
        focused: false,
        ..window()
    };
    let tree = tree_with("Send", |send| send.name = "Keep".to_owned());
    fake.set_window_after(after, behind, tree);
    let result = run_at(speed, &mut fake, "drag #2 #3");
    let stop = result.stopped.expect("the line was refused");
    assert_eq!((stop.line, stop.error.code), (1, ErrorCode::Refused));
    posted(&fake)
}

#[test]
fn a_drag_rests_short_of_its_end_and_before_each_of_what_follows() {
    let milli = Duration::from_millis(1);
    let held = |moves: &[i32]| {
        let moves: Vec<_> = moves.iter().map(|&x| to(x, 210)).collect();
        [&[to(140, 210), LEFT_DOWN], &moves[..], &[LEFT_UP]].concat()
    };
    // With no speed the pointer jumps to its first stop, and rests there.
    assert_eq!(posted_until(0, milli), held(&[238]));
    assert_eq!(posted_until(0, BEGINS), held(&[238]));
    assert_eq!(posted_until(0, BEGINS + milli), held(&[238, 239]));
    assert_eq!(posted_until(0, BEGINS + ANSWERS), held(&[238, 239]));
    let all = held(&[238, 239, 240]);
    assert_eq!(posted_until(0, BEGINS + ANSWERS + milli), all);
    assert_eq!(posted_until(0, BEGINS + ANSWERS * 2), all);
    // The whole drag, and nothing ends it.
    let mut fake = fake();
    let result = run_at(0, &mut fake, "drag #2 #3");
    assert_eq!(result.stopped, None);
    assert_eq!(posted(&fake), all);
    assert!(fake.slept() >= BEGINS + ANSWERS * 2);
}

#[test]
fn a_way_that_travels_rests_as_one_that_jumps() {
    // 98 points at 1000 a second to the first stop, and a point in a
    // thousandth of a second after each of the two rests.
    let way = Duration::from_millis(98);
    let milli = Duration::from_millis(1);
    let last = |after: Duration| {
        let posted = posted_until(1000, after);
        posted[posted.len() - 2..].to_vec()
    };
    assert_eq!(last(way + BEGINS + milli), [to(238, 210), LEFT_UP]);
    assert_eq!(last(way + BEGINS + milli * 2), [to(239, 210), LEFT_UP]);
    let there = way + BEGINS + ANSWERS + milli * 3;
    assert_eq!(last(there), [to(240, 210), LEFT_UP]);
}
