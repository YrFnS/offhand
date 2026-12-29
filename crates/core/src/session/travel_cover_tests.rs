//! With `drive.pointer_speed` set, a step of the pointer's way where
//! another window shows ends the line, as a point a line names is refused
//! there.

use super::cut_tests::{BEGUN, DRAG_BACK};
use super::fixtures::batch;
use super::pause_tests::observed;
use super::point_fixtures::picture;
use super::travel_tests::{
    LEFT_DOWN, LEFT_UP, dragged_to_send, fake, posted, run_at, speed, three_steps_held, to,
};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::fake::FakePlatform;

/// The fixture desktop with another window over the screen points from
/// `x`,`y` to `x` + 29,`y` + 19.
fn covered_at(x: i32, y: i32) -> FakePlatform {
    let mut fake = fake();
    fake.set_covers(&[Bounds {
        x,
        y,
        width: 30,
        height: 20,
    }]);
    fake
}

/// A cover on the way from #2's middle (140,210) to #3's (240,210): it
/// holds the fourth step, at 175,210 or for a drag at 174,210, and neither
/// end.
fn covered() -> FakePlatform {
    covered_at(170, 200)
}

/// The error of a line that says `before` first: what it had posted.
fn over_the_fourth_step(before: &str, x: i32) -> Error {
    let message = "where another window shows over the session's window, so the rest of the \
                   line was not posted";
    let way = format!("{before}the pointer's way passes {x},210, {message}");
    Error::new(ErrorCode::Refused, way)
}

#[test]
fn a_step_another_window_covers_ends_the_line() {
    let mut fake = covered();
    let result = run_at(1000, &mut fake, "drag #2 #3");
    let stop = result.stopped.expect("the line was refused");
    let cut = over_the_fourth_step(DRAG_BACK, 174);
    assert_eq!((stop.line, stop.error), (1, cut));
    // The steps before the cover, then back and the button let go: no step
    // on the cover or past it.
    assert_eq!(posted(&fake), three_steps_held(&[to(140, 210)]));
}

#[test]
fn a_move_to_a_point_ends_at_a_cover_on_its_way() {
    let mut fake = covered();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &speed(1000));
    // A pixel to each screen point: the pixel `x,y` is the point `x - 400, y`.
    session.pictured(picture(1200, 600));
    let lines = batch("move 540,210\nmove 640,210");
    let result = session.run(&mut fake, number, &lines).unwrap();
    let stop = result.stopped.expect("the line was refused");
    let begun = format!("{BEGUN} on the pointer's way, and then: ");
    let cut = over_the_fourth_step(&begun, 175);
    assert_eq!((stop.line, stop.error), (2, cut));
    let before = [to(140, 210), to(143, 210), to(150, 210), to(162, 210)];
    assert_eq!(posted(&fake), before);
}

#[test]
fn a_way_no_window_covers_is_travelled_where_the_desktop_can_say() {
    // No other window, and one that ends a point above the way.
    for mut fake in [covered_at(5000, 5000), covered_at(170, 190)] {
        let result = run_at(1000, &mut fake, "drag #2 #3");
        assert_eq!(result.stopped, None);
        let way = dragged_to_send();
        let expected = [vec![to(140, 210), LEFT_DOWN], way, vec![LEFT_UP]];
        assert_eq!(posted(&fake), expected.concat());
    }
}

#[test]
fn only_a_desktop_that_cannot_say_leaves_a_step_to_the_rectangle() {
    // Before the batch asks which window shows at the first step of the
    // way to #3, it asks the platform seventeen things: nine for `move #2`,
    // then for `move #3` the stop key, the element, the stop key again,
    // the windows and the pointer for the way, and before the step the stop
    // key, the windows and which one shows at #3. The eighteenth answer is
    // this one.
    let answered = |before: usize, answer: Error| {
        let mut fake = covered_at(5000, 5000);
        let (mut session, number) = observed(Mode::Drive, &mut fake, &speed(1000));
        fake.fail_after(before, answer);
        let lines = batch("move #2\nmove #3");
        let result = session.run(&mut fake, number, &lines).unwrap();
        let stopped = result.stopped.map(|stop| (stop.line, stop.error));
        (stopped, posted(&fake).len())
    };
    // The same holds of the answer before, for #3 itself.
    for before in [16, 17] {
        let failed = Error::new(ErrorCode::Io, "the desktop did not answer");
        assert_eq!(answered(before, failed.clone()), (Some((2, failed)), 1));
        // The jump and the ten steps of the way.
        let cannot_say = Error::new(ErrorCode::Unsupported, "this desktop cannot say");
        assert_eq!(answered(before, cannot_say), (None, 11));
    }
}
