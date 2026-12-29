//! With `drive.pointer_speed` set, a pointer move travels an eased way in
//! steps, and every rule drive mode keeps before an event holds before
//! each step.

use std::time::Duration;

use super::cut_tests::{BEGUN, DRAG_BACK};
use super::fixtures::{batch, fake_with, stop_code, tree_with, window};
use super::pause_tests::{grace, is_paused_midway, observed};
use super::stop_key_tests::{is_cut_at, moments, quiet};
use super::travel::{self, STEPS_MOST, TRAVEL_MOST, way};
use crate::actions::Button;
use crate::config::Drive;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{InputEvent, Platform, RawElement, Window};

pub(super) const LEFT_DOWN: InputEvent = InputEvent::ButtonDown(Button::Left);
pub(super) const LEFT_UP: InputEvent = InputEvent::ButtonUp(Button::Left);

/// The `[drive]` settings with this speed, and no grace time.
pub(super) fn speed(points: u32) -> Drive {
    Drive {
        pointer_speed: points,
        ..grace(0)
    }
}

/// The fixture tree with #3 called "Keep" in place of "Send", so a drag
/// onto it asks nobody.
fn tree() -> RawElement {
    tree_with("Send", |send| send.name = "Keep".to_owned())
}

pub(super) fn fake() -> FakePlatform {
    fake_with(tree())
}

/// How much longer `lines` sleep at `points` per second than with no
/// easing: the time their ways take. A batch also sleeps between its looks
/// for a change, which this leaves out.
fn travel_time(points: u32, lines: &str) -> Duration {
    let mut slept = [0, points].map(|points| {
        let mut fake = fake();
        assert_eq!(
            stop_code(&run_at(points, &mut fake, lines)),
            None,
            "{lines}"
        );
        fake.slept()
    });
    slept[1] -= slept[0];
    slept[1]
}

/// Runs `lines` in drive mode at `points` per second on `fake`, as a
/// session that has observed and sleeps through the fake's clock.
pub(super) fn run_at(points: u32, fake: &mut FakePlatform, lines: &str) -> super::BatchResult {
    let (mut session, number) = observed(Mode::Drive, fake, &speed(points));
    session.run(fake, number, &batch(lines)).unwrap()
}

pub(super) fn posted(fake: &FakePlatform) -> Vec<InputEvent> {
    let input = |received: &Received| match received {
        Received::Input(event) => event.clone(),
        Received::Action(..) => panic!("an accessibility action"),
    };
    fake.received().iter().map(input).collect()
}

pub(super) const fn to(x: i32, y: i32) -> InputEvent {
    InputEvent::PointerMove { x, y }
}

/// The way from #2's middle (140,210) to #3's (240,210) at 1000 points
/// per second: 0.1 s in ten steps of 10 ms, slow at both ends.
const SAVE_TO_SEND: [i32; 10] = [143, 150, 162, 175, 190, 205, 218, 230, 237, 240];

pub(super) fn save_to_send() -> Vec<InputEvent> {
    SAVE_TO_SEND.iter().map(|&x| to(x, 210)).collect()
}

/// A drag's way from #2's middle to #3's: it stops two points short of the
/// end (`drag`), after 98 points in ten steps, and goes on by a point twice.
const DRAGGED_TO_SEND: [i32; 12] = [143, 150, 161, 174, 189, 204, 217, 228, 235, 238, 239, 240];

pub(super) fn dragged_to_send() -> Vec<InputEvent> {
    DRAGGED_TO_SEND.iter().map(|&x| to(x, 210)).collect()
}

/// The jump to #2, the press, the first three steps of a drag's way to #3,
/// and the pointer back at #2, where the button is let go.
pub(super) fn three_steps_held(start: &[InputEvent]) -> Vec<InputEvent> {
    let steps = [to(143, 210), to(150, 210), to(161, 210)];
    [start, &[LEFT_DOWN], &steps, &[to(140, 210), LEFT_UP]].concat()
}

#[test]
fn a_way_eases_from_after_its_start_to_its_end_exactly() {
    let steps = way((140, 210), (240, 210), 1000);
    let points: Vec<i32> = steps.iter().map(|(_, (x, _))| *x).collect();
    assert_eq!(points, SAVE_TO_SEND);
    let waits: Vec<_> = steps.iter().map(|(wait, _)| *wait).collect();
    assert_eq!(waits, [Duration::from_millis(10); 10]);
}

#[test]
fn every_way_is_bounded_monotone_and_never_steps_in_place() {
    let ways = [
        ((140, 210), (240, 210), 1000),
        ((0, 0), (-1919, 1079), 100),
        ((-400, 599), (799, 0), 20_000),
        ((5, 5), (6, 5), 100),
        ((5, 5), (5, 9), 1500),
        // Slow ways whose first and last steps round onto one point.
        ((7, 0), (101, 70), 100),
        ((0, 0), (100, 0), 100),
        ((i32::MIN, 0), (i32::MAX, 3), 20_000),
    ];
    for (from, end, points) in ways {
        let steps = way(from, end, points);
        let label = format!("{from:?} to {end:?} at {points}");
        assert!(!steps.is_empty(), "{label}");
        assert!(steps.len() <= STEPS_MOST as usize, "{label}");
        assert_eq!(steps.last().map(|(_, at)| *at), Some(end), "{label}");
        let (dx, dy) = (
            f64::from(end.0) - f64::from(from.0),
            f64::from(end.1) - f64::from(from.1),
        );
        let time = Duration::from_secs_f64(dx.hypot(dy) / f64::from(points)).min(TRAVEL_MOST);
        let waited: Duration = steps.iter().map(|(wait, _)| *wait).sum();
        assert_eq!(waited, time, "{label}");
        let mut was = from;
        for &(_, at) in &steps {
            assert_ne!(at, was, "{label}: a step in place");
            let toward = |was: i32, at: i32, end: i32| {
                (i64::from(at) - i64::from(was)).signum()
                    * (i64::from(end) - i64::from(was)).signum()
            };
            assert!(toward(was.0, at.0, end.0) >= 0, "{label}: back on x");
            assert!(toward(was.1, at.1, end.1) >= 0, "{label}: back on y");
            was = at;
        }
    }
    assert_eq!(way((7, 7), (7, 7), 1000), [(Duration::ZERO, (7, 7))]);
}

#[test]
fn a_long_slow_way_takes_a_second_at_most_in_a_hundred_steps() {
    let steps = way((0, 0), (1900, 0), 100);
    assert_eq!(steps.len(), STEPS_MOST as usize);
    let waited: Duration = steps.iter().map(|(wait, _)| *wait).sum();
    assert_eq!(waited, TRAVEL_MOST);
}

/// The longest wait before one step of the way from 0,0 to `end`.
fn longest_wait(end: (i32, i32), points: u32) -> Duration {
    let waits = way((0, 0), end, points).into_iter().map(|(wait, _)| wait);
    waits.max().expect("a way has a step")
}

#[test]
fn the_longest_wait_before_a_step_is_six_parts_of_a_slow_diagonal() {
    // A diagonal of 70 points at the slowest speed the config takes has a
    // part of 14.1 ms for each point. The steps of its last six parts
    // round onto the point before the end and onto the end, each posted
    // once, so the last step waits for all six.
    let longest = longest_wait((70, 70), 100);
    assert_eq!(longest, Duration::from_nanos(84_852_814));
    // No way waits longer: every one of up to 150 points a side, and
    // longer ones flat, sloped and diagonal, across the setting's speeds.
    // A way the other way round, or with its sides swapped, has the same
    // waits.
    for points in [100, 101, 137, 150, 1000, 20_000] {
        let short = (1..=150).flat_map(|dx| (0..=dx).map(move |dy| (dx, dy)));
        let long = (151..6000).step_by(13);
        let long = long.flat_map(|dx| [0, dx / 3, dx].map(|dy| (dx, dy)));
        for end in short.chain(long) {
            let wait = longest_wait(end, points);
            assert!(wait <= longest, "{wait:?} to {end:?} at {points}");
        }
    }
}

#[test]
fn a_line_that_moves_no_pointer_asks_the_platform_nothing_more_at_a_speed() {
    // A failure scripted for one call falls on the same call with a speed
    // and without, whichever call it is: a read of the windows or of the
    // pointer before such a line would take the failure and hide it.
    let failed = Error::new(ErrorCode::Io, "the desktop did not answer");
    for lines in ["key tab", "type \"ab\""] {
        for calls in 0..12 {
            let [jumps, travels] = [0, 1000].map(|points| {
                let mut fake = fake();
                let (mut session, number) = observed(Mode::Drive, &mut fake, &speed(points));
                fake.fail_after(calls, failed.clone());
                let result = session.run(&mut fake, number, &batch(lines));
                (result.map(|result| result.stopped), posted(&fake))
            });
            assert_eq!(jumps, travels, "{lines}: {calls}");
        }
    }
}

#[test]
fn with_no_speed_a_move_jumps_as_it_always_did() {
    let mut fake = fake();
    let result = run_at(0, &mut fake, "move #2\nmove #3\ndrag #2 #3");
    assert_eq!(stop_code(&result), None);
    let jumps = [to(140, 210), to(240, 210), to(140, 210), LEFT_DOWN];
    let end = [to(238, 210), to(239, 210), to(240, 210), LEFT_UP];
    assert_eq!(posted(&fake), [&jumps[..], &end].concat());
}

#[test]
fn a_move_travels_from_where_the_pointer_is_in_steps_of_its_own() {
    let mut fake = fake();
    let result = run_at(1000, &mut fake, "move #2\nmove #3");
    assert_eq!(stop_code(&result), None);
    // The fake cannot say where the pointer is before its first move, so
    // that one jumps.
    assert_eq!(posted(&fake), [vec![to(140, 210)], save_to_send()].concat());
    assert_eq!(
        travel_time(1000, "move #2\nmove #3"),
        Duration::from_millis(100)
    );
    assert_eq!(
        travel_time(100, "move #2\nmove #6"),
        TRAVEL_MOST,
        "a long way, slowly"
    );
}

#[test]
fn a_pointer_outside_the_window_jumps_in_and_one_already_there_stays() {
    let mut fake = fake();
    // Right of the window, which ends before x 800.
    fake.input(&to(900, 50)).unwrap();
    let result = run_at(1000, &mut fake, "move #2\nmove #2");
    assert_eq!(stop_code(&result), None);
    assert_eq!(posted(&fake), [to(900, 50), to(140, 210), to(140, 210)]);
}

#[test]
fn a_drag_holds_the_button_along_the_way() {
    let mut fake = fake();
    let result = run_at(1000, &mut fake, "drag #2 #3");
    assert_eq!(stop_code(&result), None);
    let way = dragged_to_send();
    let expected = [vec![to(140, 210), LEFT_DOWN], way, vec![LEFT_UP]];
    assert_eq!(posted(&fake), expected.concat());
}

#[test]
fn a_stop_on_the_way_posts_no_further_step_and_lets_the_button_go() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &speed(1000));
    // The line's two looks, then one before the jump, the press and each
    // of three steps.
    quiet(&mut fake, 2 + 2 + 3);
    fake.press(&moments([0, 1]));
    let result = session
        .run(&mut fake, number, &batch("drag #2 #3"))
        .unwrap();
    is_cut_at(&result, 1, DRAG_BACK);
    assert_eq!(posted(&fake), three_steps_held(&[to(140, 210)]));
}

#[test]
fn the_persons_own_input_on_the_way_pauses_and_lets_the_button_go() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &speed(1000));
    fake.person().acts_after(2 + 2 + 3, Duration::ZERO);
    let result = session
        .run(&mut fake, number, &batch("drag #2 #3"))
        .unwrap();
    // They used the keyboard, or a button: the pointer is where the line
    // left it, and goes back as after any cut.
    is_paused_midway(&result, 1, DRAG_BACK);
    assert_eq!(posted(&fake), three_steps_held(&[to(140, 210)]));
}

#[test]
fn a_window_that_leaves_the_front_on_the_way_ends_the_line() {
    let mut fake = fake();
    let behind = Window {
        focused: false,
        ..window()
    };
    // After the third step's wait and before the fourth's.
    fake.set_window_after(Duration::from_millis(35), behind, tree());
    let result = run_at(1000, &mut fake, "move #2\ndrag #2 #3");
    let stop = result.stopped.expect("the line was refused");
    assert_eq!((stop.line, stop.error.code), (2, ErrorCode::Refused));
    assert!(
        stop.error.message.contains("not in front"),
        "{}",
        stop.error.message
    );
    let start = [to(140, 210), to(140, 210)];
    assert_eq!(posted(&fake), three_steps_held(&start));
}

#[test]
fn a_step_outside_the_window_as_it_is_now_ends_the_line() {
    let mut fake = fake();
    // The window moves right after the second step: its left edge is at
    // x 180 then, so the third step at 162 is outside it and #3's middle,
    // at 240, is still inside.
    let bounds = Bounds {
        x: 180,
        ..window().bounds
    };
    let moved = Window { bounds, ..window() };
    fake.set_window_after(Duration::from_millis(25), moved, tree());
    let result = run_at(1000, &mut fake, "move #2\nmove #3");
    let stop = result.stopped.expect("the line was refused");
    assert_eq!((stop.line, stop.error.code), (2, ErrorCode::Refused));
    let message = "the pointer's way passes 162,210, outside the session's window as it is now, \
                   so the rest of the line was not posted";
    let begun = format!("{BEGUN} on the pointer's way, and then: {message}");
    assert_eq!(stop.error.message, begun);
    assert_eq!(posted(&fake), [to(140, 210), to(143, 210), to(150, 210)]);
}

#[test]
fn inside_holds_a_step_to_the_windows_rectangle() {
    let bounds = window().bounds;
    assert_eq!(travel::inside(bounds, -400, 0), Ok(()));
    assert_eq!(travel::inside(bounds, 799, 599), Ok(()));
    for (x, y) in [(800, 10), (10, 600), (-401, 10)] {
        let error = travel::inside(bounds, x, y).unwrap_err();
        assert_eq!(error.code, ErrorCode::Refused, "{x},{y}");
    }
}
