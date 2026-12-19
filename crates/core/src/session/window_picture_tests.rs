//! A point is a pixel of a picture, and a `window` line that moves the
//! window or changes its size makes the picture one of a window that was
//! otherwise: the point is a `stale_ref` until a new picture is sent.

use super::fixtures::{batch, stop_code};
use super::point_fixtures::{LEFT_DOWN, LEFT_UP, picture, to};
use super::window::picture_is_old;
use super::window_tests::{LINES, desk, observed};
use crate::actions::WindowChange;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Shown;
use crate::platform::Platform;

#[test]
fn a_point_of_a_picture_from_before_the_line_is_a_stale_ref() {
    for (line, change) in LINES {
        if change == WindowChange::Front {
            continue;
        }
        // In the batch of the line itself.
        let mut fake = desk(true);
        let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
        let lines = batch(&format!("{line}\nclick 5,5"));
        let result = session.run(&mut fake, number, &lines).unwrap();
        let stop = result.stopped.expect("the point stops the batch");
        assert_eq!((result.done, stop.line), (1, 2), "{line}");
        assert_eq!(stop.error, picture_is_old(), "{line}");
        assert_eq!(stop.error.code, ErrorCode::StaleRef);
        assert!(fake.received().is_empty(), "{line}: the pointer moved");

        // In a batch after it, which is refused whole before it starts.
        let mut fake = desk(true);
        let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
        session.run(&mut fake, number, &batch(line)).unwrap();
        let next = session.run(&mut fake, number, &batch("key enter\nmove 5,5"));
        assert_eq!(next.expect_err("no line of it runs"), picture_is_old());
        assert!(fake.received().is_empty(), "{line}: a line ran");
    }
}

#[test]
fn a_new_picture_gives_the_points_of_the_window_where_it_now_is() {
    let mut fake = desk(true);
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
    session
        .run(&mut fake, number, &batch("window move 100,50"))
        .unwrap();
    // A snapshot alone brings no picture, so a point still has none.
    let (number, _) = session.observe(&mut fake).unwrap();
    let unseen = session.run(&mut fake, number, &batch("click 5,5"));
    assert_eq!(unseen.expect_err("no picture").code, ErrorCode::StaleRef);

    let bounds = fake.windows().unwrap()[0].bounds;
    session.pictured(Shown {
        bounds,
        width: 1200,
        height: 600,
    });
    let result = session.run(&mut fake, number, &batch("click 5,5")).unwrap();
    assert_eq!(result.stopped, None);
    assert_eq!(fake.received(), [to(105, 55), LEFT_DOWN, LEFT_UP]);
}

#[test]
fn a_line_that_changes_no_place_or_size_keeps_the_picture() {
    // `window front` moves nothing, so the pixel is where it was.
    let mut fake = desk(false);
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
    let lines = batch("window front\nclick 5,5");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.stopped), (2, None));
    assert_eq!(fake.received(), [to(-395, 5), LEFT_DOWN, LEFT_UP]);

    // A line that a mode only checks, or does not run, changes nothing.
    for (mode, code) in [
        (Mode::DryRun, None),
        (Mode::Background, Some(ErrorCode::NeedsDrive)),
    ] {
        let mut fake = desk(true);
        let (mut session, number) = observed(mode, Desktop::Person, &mut fake);
        let lines = batch("window move 10,20");
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(stop_code(&result), code, "{mode:?}");
        let pointed = session.run(&mut fake, number, &batch("move 5,5"));
        let pointed = pointed.expect("the picture is still the latest");
        // Background mode has no pointer, which is all that stops it.
        assert_eq!(stop_code(&pointed), code, "{mode:?}");
    }
}

/// A `window` line that was refused may have changed a part of the window,
/// so the picture is forgotten all the same, and the answer does not say
/// that the line ran.
#[test]
fn a_refused_window_line_forgets_the_picture_and_is_not_said_to_have_run() {
    // Refused after the request: the app takes a part of the size.
    let mut fake = desk(true);
    fake.set_size_limits((300, 200), (u32::MAX, u32::MAX));
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
    let refused = session.run(&mut fake, number, &batch("window resize 100x100"));
    assert_eq!(stop_code(&refused.unwrap()), Some(ErrorCode::Refused));
    let next = session.run(&mut fake, number, &batch("move 5,5"));
    let stale = next.expect_err("no line of it runs");
    assert_eq!(stale, picture_is_old());
    assert!(
        stale
            .message
            .contains("whether that line ran or was refused")
    );
    assert!(!stale.message.contains("has run"), "{stale}");

    // Refused before anything was asked: a minimized window is not moved.
    // A new picture is sent after the minimize, so only the move forgets.
    let mut fake = desk(true);
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
    session
        .run(&mut fake, number, &batch("window minimize"))
        .unwrap();
    let (number, _) = session.observe(&mut fake).unwrap();
    session.pictured(picture(1200, 600));
    let refused = session.run(&mut fake, number, &batch("window move 1,1"));
    assert_eq!(stop_code(&refused.unwrap()), Some(ErrorCode::Refused));
    assert_eq!(fake.window_changes().len(), 1, "the move was not asked");
    let next = session.run(&mut fake, number, &batch("move 5,5"));
    assert_eq!(next.expect_err("no line of it runs"), picture_is_old());
    assert!(fake.received().is_empty());
}
