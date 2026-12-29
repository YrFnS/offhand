//! What a drag of drive mode posts at its end, where it rests, and how it
//! ends when it is cut short.

use std::time::Duration;

use super::cut_tests::{DRAG_BACK, DRAG_CUT};
use super::drag::{ANSWERS, BEGINS, rest, short_of};
use super::fixtures::{tree_with, window};
use super::travel_tests::{LEFT_DOWN, LEFT_UP, fake, posted, run_at, to};
use crate::error::ErrorCode;
use crate::perception::Bounds;
use crate::platform::fake::FakePlatform;
use crate::platform::{InputEvent, RawElement, Window};

#[test]
fn the_short_moves_come_from_the_side_of_the_start_and_stay_inside_a_small_end() {
    let shorts = |to, from, inside| [2, 1].map(|by| short_of(to, from, by, inside));
    assert_eq!(shorts(240, 140, None), [238, 239]);
    assert_eq!(shorts(-250, 140, None), [-248, -249]);
    // A start that is nearer is not passed: the pointer stays on it.
    assert_eq!(shorts(6, 5, None), [5, 5]);
    assert_eq!(shorts(7, 7, None), [7, 7]);
    // The ends of what a number holds.
    let far = shorts(i32::MAX, i32::MIN, None);
    assert_eq!(far, [i32::MAX - 2, i32::MAX - 1]);
    // An element of three points from 100 on has its middle at 101: no
    // move goes to 99 or to 103, which are beside it.
    assert_eq!(shorts(101, 0, Some((100, 3))), [100, 100]);
    assert_eq!(shorts(101, 500, Some((100, 3))), [102, 102]);
    // One of four points has its middle at 102, with one point after it:
    // from five on there are three places from either side.
    assert_eq!(shorts(102, 500, Some((100, 4))), [103, 103]);
    assert_eq!(shorts(102, 0, Some((100, 5))), [100, 101]);
    assert_eq!(shorts(102, 500, Some((100, 5))), [104, 103]);
    // In one of a single point each is the end itself, and a wide one
    // changes nothing.
    assert_eq!(shorts(100, 0, Some((100, 1))), [100, 100]);
    assert_eq!(shorts(240, 140, Some((200, 80))), [238, 239]);
}

/// The fixture tree with #3 called "Keep", three points wide and high at
/// 200,200 when `small`.
fn keep(small: bool) -> RawElement {
    tree_with("Send", |send| {
        send.name = "Keep".to_owned();
        if small {
            send.bounds = Some(Bounds {
                x: 200,
                y: 200,
                width: 3,
                height: 3,
            });
        }
    })
}

#[test]
fn a_drag_onto_a_small_element_moves_inside_it_only() {
    let mut fake = super::fixtures::fake_with(keep(true));
    let result = run_at(0, &mut fake, "drag #2 #3");
    assert_eq!(result.stopped, None);
    // From 140,210, left of it and below: its middle is 201,201.
    let inside = [to(200, 202), to(200, 202), to(201, 201)];
    let all = [&[to(140, 210), LEFT_DOWN], &inside[..], &[LEFT_UP]].concat();
    assert_eq!(posted(&fake), all);
}

#[test]
fn only_the_last_two_moves_and_the_release_are_rested_before() {
    let rests: Vec<_> = (1..=7).rev().map(rest).collect();
    let (begins, answers) = (Some(BEGINS), Some(ANSWERS));
    assert_eq!(rests, [None, None, None, None, begins, answers, answers]);
}

#[test]
fn the_rests_are_as_long_as_a_page_was_dropped_on_with() {
    // `BEGINS` is what an app has to begin a drag of its own after the press
    // and the first move, and `ANSWERS` what it has to answer a move before
    // the next one and before the release. With these a page in Edge got its
    // `drop` on GitHub's Windows runner (`drag_page` of the Windows crate).
    // With none it got no `drop`, and nothing between was tried there.
    assert_eq!(BEGINS, Duration::from_millis(500));
    assert_eq!(ANSWERS, Duration::from_millis(200));
}

/// `drag #2 #3` at `speed`, on a desktop whose window is `later` once the
/// line has rested for `after`: the code it stopped with, what it said, and
/// what it had posted.
fn cut(speed: u32, after: Duration, later: (Window, RawElement)) -> (String, Vec<InputEvent>) {
    let mut fake = fake();
    fake.set_window_after(after, later.0, later.1);
    cut_on(speed, &mut fake)
}

fn cut_on(speed: u32, fake: &mut FakePlatform) -> (String, Vec<InputEvent>) {
    let result = run_at(speed, fake, "drag #2 #3");
    let stop = result.stopped.expect("the line was refused");
    assert_eq!((stop.line, stop.error.code), (1, ErrorCode::Refused));
    assert!(fake.asked().is_empty(), "nobody is asked");
    (stop.error.message, posted(fake))
}

/// What the drag has posted when the session's window leaves the front
/// after `after`.
fn posted_until(speed: u32, after: Duration) -> Vec<InputEvent> {
    let behind = Window {
        focused: false,
        ..window()
    };
    let (said, posted) = cut(speed, after, (behind, keep(false)));
    assert!(said.contains("not in front"), "{said}");
    posted
}

/// The press at #2, moves along y 210 to each of `moves`, and the pointer
/// back at #2 with the button let go there.
fn back_after(moves: &[i32]) -> Vec<InputEvent> {
    let moves: Vec<_> = moves.iter().map(|&x| to(x, 210)).collect();
    let (held, back) = ([to(140, 210), LEFT_DOWN], [to(140, 210), LEFT_UP]);
    [&held[..], &moves[..], &back].concat()
}

#[test]
fn a_drag_rests_short_of_its_end_and_before_each_of_what_follows() {
    let milli = Duration::from_millis(1);
    // With no speed the pointer jumps to its first stop, and rests there.
    assert_eq!(posted_until(0, milli), back_after(&[238]));
    assert_eq!(posted_until(0, BEGINS), back_after(&[238]));
    assert_eq!(posted_until(0, BEGINS + milli), back_after(&[238, 239]));
    assert_eq!(posted_until(0, BEGINS + ANSWERS), back_after(&[238, 239]));
    let there = back_after(&[238, 239, 240]);
    assert_eq!(posted_until(0, BEGINS + ANSWERS + milli), there);
    assert_eq!(posted_until(0, BEGINS + ANSWERS * 2), there);
    // The whole drag, and nothing ends it.
    let mut fake = fake();
    let result = run_at(0, &mut fake, "drag #2 #3");
    assert_eq!(result.stopped, None);
    let moves = [to(238, 210), to(239, 210), to(240, 210)];
    let all = [&[to(140, 210), LEFT_DOWN], &moves[..], &[LEFT_UP]].concat();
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
        posted[posted.len() - 3..].to_vec()
    };
    let back = [to(140, 210), LEFT_UP];
    let ends = |x: i32| [&[to(x, 210)], &back[..]].concat();
    assert_eq!(last(way + BEGINS + milli), ends(238));
    assert_eq!(last(way + BEGINS + milli * 2), ends(239));
    assert_eq!(last(way + BEGINS + ANSWERS + milli * 3), ends(240));
}

#[test]
fn a_drag_cut_short_lets_go_where_it_began_and_says_so() {
    // While it rests, where the system's drag and drop would drop.
    let behind = Window {
        focused: false,
        ..window()
    };
    let rested = Duration::from_millis(1);
    let (said, posted) = cut(0, rested, (behind.clone(), keep(false)));
    assert!(said.starts_with(DRAG_BACK), "{said}");
    assert_eq!(posted, back_after(&[238]));
    // The app has the time of an answer for the move back, and the button
    // comes up after it.
    let mut fake = fake();
    fake.set_window_after(rested, behind, keep(false));
    cut_on(0, &mut fake);
    assert_eq!(fake.slept(), BEGINS + ANSWERS);
}

#[test]
fn a_press_that_is_cut_before_the_pointer_moved_is_let_go_there() {
    // Nothing is over the end at 240,210, and a window is over the way's
    // last points before it: the first short move is not posted.
    let mut fake = fake();
    fake.set_covers(&[Bounds {
        x: 236,
        y: 200,
        width: 4,
        height: 20,
    }]);
    let (said, posted) = cut_on(0, &mut fake);
    let way = "the pointer's way passes 238,210, where another window shows over the session's \
               window, so the rest of the line was not posted";
    assert_eq!(said, format!("{DRAG_CUT}{way}"));
    assert_eq!(posted, [to(140, 210), LEFT_DOWN, LEFT_UP]);
    // One over the second short move alone ends it after the first.
    let mut fake = self::fake();
    fake.set_covers(&[Bounds {
        x: 239,
        y: 200,
        width: 1,
        height: 20,
    }]);
    let (said, posted) = cut_on(0, &mut fake);
    assert!(said.contains("the pointer's way passes 239,210"), "{said}");
    assert_eq!(posted, back_after(&[238]));
}

#[test]
fn an_end_that_turned_risky_while_the_drag_rested_is_not_dropped_on() {
    // "Keep" at the press, and "Send" from 50 ms into the first rest, as a
    // place to drop on that a page shows once the drag has begun.
    let send = super::fixtures::tree();
    let (said, posted) = cut(0, Duration::from_millis(50), (window(), send));
    let judged = "the drag was ended because this came to lie on its end during the drag, and \
                  nobody is asked while a button is down: button \"Send\", which matches the \
                  risk word `send`, is at the middle of #3";
    assert!(said.starts_with(&format!("{DRAG_BACK}{judged}")), "{said}");
    // Every move went out, and the button came up where the drag began.
    assert_eq!(posted, back_after(&[238, 239, 240]));
}

#[test]
fn the_end_is_judged_before_the_last_looks_at_the_stop_key_and_the_front() {
    // Both from the last rest on: "Send" at the end, and the window behind.
    // The judgement asks the app, so it comes first, and the looks that cost
    // nothing are the last before the release: the answer is the judgement's.
    let behind = Window {
        focused: false,
        ..window()
    };
    let rested = BEGINS + ANSWERS + Duration::from_millis(1);
    let (said, posted) = cut(0, rested, (behind, super::fixtures::tree()));
    assert!(said.contains("came to lie on its end"), "{said}");
    assert_eq!(posted, back_after(&[238, 239, 240]));
}

#[test]
fn an_end_that_cannot_be_read_again_is_not_said_to_have_something_on_it() {
    use super::admit::Step;
    use super::fixtures::{WINDOW, handle, rules, session};
    use super::point::Place;

    // An element of a window that the session's owns is read once more. The
    // line took this one for "Save", and the desktop reads "Keep".
    let mut fake = fake();
    let mut session = session(crate::modes::Mode::Drive);
    let (_, seen) = session.observe(&mut fake).unwrap();
    let mut element = seen
        .elements()
        .iter()
        .find(|one| one.id == 3)
        .unwrap()
        .clone();
    element.name = "Save".to_owned();
    let end = || {
        Place::Element(super::fresh::Spot {
            element: element.clone(),
            handle: handle(3),
            window: Some(WINDOW),
            risky_there: false,
            texts: Vec::new(),
        })
    };
    let step = Step::Drag {
        from: end(),
        to: end(),
    };
    let error = super::drag::lands(&mut fake, WINDOW, (&step, &LEFT_UP), &rules()).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert_eq!(
        error.message,
        "#3 is no longer what the snapshot listed; observe again"
    );
}
