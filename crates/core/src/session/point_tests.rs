//! A point is a pixel of the picture the session last sent of its window,
//! and a place in that window as it is when the line runs.

use super::cut_tests::DRAG_CUT;
use super::fixtures::{MODES, batch, fake, run, session, stop_code, tree, window};
use super::point_fixtures::{
    Desk, LEFT_DOWN, LEFT_UP, picture, pictured, run_pictured, to, window_at,
};
use crate::actions::Direction;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Shown};
use crate::platform::InputEvent;
use crate::platform::fake::{FakePlatform, Received};

const NO_PICTURE: &str = "a point is a pixel of a picture of the window, and the session sent \
    none with its current snapshot; call observe with `screenshot: true` and name a pixel of \
    that picture";

/// Asserts that `line`, run alone on `fake` in every mode after a picture
/// with a pixel to each screen point, stops with `error`, with nothing
/// posted and nobody asked.
fn stops(fake: impl Fn() -> FakePlatform, line: &str, error: &Error) {
    for mode in MODES {
        let mut fake = fake();
        let result = run_pictured(mode, &mut fake, line);
        let stopped = result.stopped.map(|stop| stop.error);
        assert_eq!(stopped.as_ref(), Some(error), "{mode:?}: {line}");
        assert!(fake.received().is_empty(), "{mode:?}: {line}");
        assert!(fake.asked().is_empty(), "{mode:?}: {line}");
    }
}

/// Where drive mode takes the pointer for `move x,y` after `shown` was
/// sent of the fixture window.
fn moved_to(shown: Shown, pixel: &str) -> Vec<Received> {
    let mut fake = fake();
    let (mut session, number) = pictured(Mode::Drive, &mut fake, shown);
    let line = batch(&format!("move {pixel}"));
    let result = session.run(&mut fake, number, &line).unwrap();
    assert_eq!(result.stopped, None, "{pixel}");
    fake.received().to_vec()
}

#[test]
fn a_pixel_of_the_picture_takes_the_pointer_to_its_place_in_the_window() {
    // The window starts 400 points left of the main monitor.
    let mut fake = fake();
    let lines = "move 640,400\nscroll 10,20 down 2";
    let result = run_pictured(Mode::Drive, &mut fake, lines);
    assert_eq!(result.stopped, None);
    let wheel = InputEvent::Wheel {
        direction: Direction::Down,
        amount: 2,
    };
    assert_eq!(
        fake.received(),
        [to(240, 400), to(-390, 20), Received::Input(wheel)]
    );
    // The first and the last pixel are the window's corners.
    assert_eq!(moved_to(picture(1200, 600), "0,0"), [to(-400, 0)]);
    assert_eq!(moved_to(picture(1200, 600), "1199,599"), [to(799, 599)]);
}

#[test]
fn a_pixel_maps_through_the_scale_of_its_picture() {
    // A picture made smaller to fit its message: a pixel covers two screen
    // points each way, and stands for the one in its middle.
    let small = picture(600, 300);
    assert_eq!(moved_to(small, "0,0"), [to(-399, 1)]);
    assert_eq!(moved_to(small, "320,200"), [to(241, 401)]);
    assert_eq!(moved_to(small, "599,299"), [to(799, 599)]);
    // A display that packs two pixels into a screen point each way.
    let dense = picture(2400, 1200);
    assert_eq!(moved_to(dense, "1280,800"), [to(240, 400)]);
    assert_eq!(moved_to(dense, "1281,801"), [to(240, 400)]);
    assert_eq!(moved_to(dense, "2399,1199"), [to(799, 599)]);
    // A picture that is not the window's shape scales each way by itself.
    assert_eq!(moved_to(picture(400, 600), "200,300"), [to(201, 300)]);
}

#[test]
fn a_batch_that_names_a_point_needs_the_picture_of_its_snapshot() {
    let none = Error::new(ErrorCode::StaleRef, NO_PICTURE);
    for mode in MODES {
        let mut fake = fake();
        let mut session = session(mode);
        // Nothing was observed: the line before the point does not run.
        let lines = batch("wait 5\nmove 640,400");
        session.pictured(picture(1200, 600));
        let error = session.run(&mut fake, 0, &lines).unwrap_err();
        assert_eq!(
            error, none,
            "{mode:?}: a picture of no snapshot is not kept"
        );

        // A snapshot that came with no picture.
        let (number, _) = session.observe(&mut fake).unwrap();
        let error = session.run(&mut fake, number, &lines).unwrap_err();
        assert_eq!(error, none, "{mode:?}");

        // The picture of one snapshot is not the picture of the next.
        session.pictured(picture(1200, 600));
        assert!(fake.received().is_empty(), "{mode:?}");
        // The batch starts; background mode then has no pointer to move.
        let ran = session.run(&mut fake, number, &lines).unwrap();
        let needs_drive = (mode == Mode::Background).then_some(ErrorCode::NeedsDrive);
        assert_eq!(stop_code(&ran), needs_drive, "{mode:?}");
        let posted = fake.received().len();
        let (next, _) = session.observe(&mut fake).unwrap();
        let error = session.run(&mut fake, next, &lines).unwrap_err();
        assert_eq!(error, none, "{mode:?}");

        // Nor of a snapshot that failed after it.
        session.pictured(picture(1200, 600));
        fake.fail_after(usize::from(mode != Mode::DryRun), none.clone());
        session.observe(&mut fake).unwrap_err();
        let error = session.run(&mut fake, next, &lines).unwrap_err();
        assert_eq!(error, none, "{mode:?}");
        assert_eq!(fake.received().len(), posted, "{mode:?}");
    }
}

#[test]
fn a_line_with_no_point_needs_no_picture() {
    let result = run(Mode::Drive, &mut fake(), "move #2\nwait 5");
    assert_eq!(result.stopped, None);
}

#[test]
fn a_pixel_the_picture_lacks_is_an_invalid_command() {
    let lacks = |pixel: &str| {
        let message = format!(
            "the picture has no pixel {pixel}: it is 1200 by 600 pixels, counted from 0,0 at its \
             top left"
        );
        Error::new(ErrorCode::InvalidCommand, message)
    };
    for (line, pixel) in [
        ("move 1200,100", "1200,100"),
        ("move 100,600", "100,600"),
        ("click 5000,5000", "5000,5000"),
        ("scroll 1300,10 down", "1300,10"),
        ("move 4294967295,5", "4294967295,5"),
        // Each end of a drag is a pixel, and so is the point of a line
        // that names an element too.
        ("drag 10,10 1300,10", "1300,10"),
        ("drag 1300,10 10,10", "1300,10"),
        ("drag #2 1300,10", "1300,10"),
    ] {
        stops(fake, line, &lacks(pixel));
    }
}

#[test]
fn a_window_that_moved_takes_its_points_with_it() {
    for mode in MODES {
        let mut fake = fake();
        let (mut session, number) = pictured(mode, &mut fake, picture(1200, 600));
        fake.set_window(window_at(1000, 50, 1200, 600), tree());
        let result = session.run(&mut fake, number, &batch("move 640,400"));
        // Background mode has no pointer to move there.
        let (code, posted) = match mode {
            Mode::DryRun => (None, Vec::new()),
            Mode::Background => (Some(ErrorCode::NeedsDrive), Vec::new()),
            Mode::Auto | Mode::Drive => (None, vec![to(1640, 450)]),
        };
        assert_eq!(stop_code(&result.unwrap()), code, "{mode:?}");
        assert_eq!(fake.received(), posted, "{mode:?}");
    }
}

#[test]
fn a_window_of_another_size_makes_the_picture_stale() {
    for (width, height) in [(1000, 600), (1200, 601)] {
        let message = format!(
            "the session's window is {width} by {height} now and was 1200 by 600 in the picture, \
             so a pixel of that picture is no longer a place in it; observe again with \
             `screenshot: true`"
        );
        let stale = Error::new(ErrorCode::StaleRef, message);
        for mode in MODES {
            let mut fake = fake();
            let (mut session, number) = pictured(mode, &mut fake, picture(1200, 600));
            fake.set_window(window_at(-400, 0, width, height), tree());
            // The pixel is inside the window as it is now, all the same.
            let result = session.run(&mut fake, number, &batch("move 10,10"));
            let stopped = result.unwrap().stopped.map(|stop| stop.error);
            assert_eq!(stopped.as_ref(), Some(&stale), "{mode:?}");
            assert!(fake.received().is_empty(), "{mode:?}");
        }
    }
}

#[test]
fn a_point_another_window_covers_is_refused() {
    // The cover holds the pixels from 600,350 to 699,449.
    let covered = || {
        let mut fake = fake();
        fake.set_covers(&[Bounds {
            x: 200,
            y: 350,
            width: 100,
            height: 100,
        }]);
        fake
    };
    let over = |point: &str| {
        let message = format!(
            "another window shows at the point {point}, over the session's window; a point is \
             taken only where the observed window shows"
        );
        Error::new(ErrorCode::Refused, message)
    };
    stops(covered, "move 640,400", &over("640,400"));
    stops(covered, "drag 10,10 699,449", &over("699,449"));
    // Where nothing covers the window, it shows.
    let mut fake = covered();
    let result = run_pictured(Mode::Drive, &mut fake, "move 599,400\nmove 700,450");
    assert_eq!(result.stopped, None);
    assert_eq!(fake.received(), [to(199, 400), to(300, 450)]);
}

#[test]
fn only_a_desktop_that_cannot_say_leaves_the_rectangle_to_decide() {
    // A dry run asks the platform three things: the window's elements when
    // it observes, then for this line the windows, then which one shows at
    // the point. The third answer fails.
    let mut fake = fake();
    fake.set_covers(&[]);
    let failed = Error::new(ErrorCode::Io, "the desktop did not answer");
    fake.fail_after(2, failed.clone());
    let result = run_pictured(Mode::DryRun, &mut fake, "move 640,400");
    assert_eq!(result.stopped.map(|stop| stop.error), Some(failed));
}

#[test]
fn drive_mode_takes_no_point_of_a_window_that_is_not_in_front() {
    let mut fake = fake();
    let mut behind = window();
    behind.focused = false;
    fake.set_window(behind, tree());
    let result = run_pictured(Mode::Drive, &mut fake, "move 640,400");
    assert_eq!(
        result.stopped.map(|stop| stop.error.message).as_deref(),
        Some(super::front_tests::BEHIND)
    );
    assert!(fake.received().is_empty());
}

#[test]
fn background_mode_has_no_pointer_for_a_point() {
    for line in ["move 640,400", "scroll 640,400 down"] {
        let mut fake = fake();
        let result = run_pictured(Mode::Background, &mut fake, line);
        let stop = result.stopped.expect("the line stops").error;
        assert_eq!(stop.code, ErrorCode::NeedsDrive, "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
    let result = run_pictured(Mode::Background, &mut fake(), "scroll 640,400 down");
    assert_eq!(
        result.stopped.unwrap().error.message,
        "background mode cannot do this: only the pointer reaches a point"
    );
}

/// Runs `line` in `mode` on a screen whose windows become `later` after
/// `reads` reads of them, and returns what stopped it.
fn run_as_the_windows_become(
    mode: Mode,
    reads: usize,
    later: Vec<crate::platform::Window>,
    line: &str,
) -> (Error, Desk) {
    let mut desk = Desk::new();
    let (mut session, number) = pictured(mode, &mut desk, picture(1200, 600));
    desk.later = Some((reads, later));
    let result = session.run(&mut desk, number, &batch(line)).unwrap();
    (result.stopped.expect("the line stops").error, desk)
}

#[test]
fn a_window_that_is_gone_is_a_stale_ref() {
    for mode in MODES {
        let (error, desk) = run_as_the_windows_become(mode, 0, Vec::new(), "move 640,400");
        let gone = "the session's window is gone; observe again";
        assert_eq!(error, Error::new(ErrorCode::StaleRef, gone), "{mode:?}");
        assert!(desk.fake.received().is_empty(), "{mode:?}");
    }
}

#[test]
fn a_window_that_moves_midway_gets_none_of_the_rest() {
    // The windows are read once when the line is admitted and twice before
    // each event. The window moves after the second event: the third, the
    // move to where the drag ends, is not posted, and the button the line
    // holds is let go.
    let moved = vec![window_at(-300, 0, 1200, 600)];
    let line = "drag 10,10 30,40";
    let (error, desk) = run_as_the_windows_become(Mode::Drive, 5, moved, line);
    let message = "the session's window moved while the line ran, so the rest of the line was \
                   not posted; observe again";
    let said = format!("{DRAG_CUT}{message}");
    assert_eq!(error, Error::new(ErrorCode::StaleRef, said));
    assert_eq!(desk.fake.received(), [to(-390, 10), LEFT_DOWN, LEFT_UP]);
    assert!(desk.fake.asked().is_empty());
}

#[test]
fn the_persons_own_input_pauses_a_line_that_names_points() {
    // Beside the look at the window, each event waits for a look at the
    // person's mouse and keyboard. A line that gets to post takes two such
    // looks, and one more before each event: they take the mouse when the
    // button is down, 300 ms into the batch, which is the default grace
    // time. The pointer does not leave for where the drag ends.
    let mut fake = fake();
    let (mut session, number) = pictured(Mode::Drive, &mut fake, picture(1200, 600));
    fake.person()
        .acts_after(2 + 2, std::time::Duration::from_millis(300));
    let line = batch("drag 10,10 30,40");
    let result = session.run(&mut fake, number, &line).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(session.paused());
    assert_eq!(fake.received(), [to(-390, 10), LEFT_DOWN, LEFT_UP]);
}

#[test]
fn a_line_that_names_only_elements_is_not_asked_what_shows_there() {
    // Another window covers the whole of this one. The rule is for the
    // points a line names: the middle of an element is held to the
    // window's rectangle by `front`, as it was.
    let mut fake = fake();
    fake.set_covers(&[window().bounds]);
    let result = run(Mode::Drive, &mut fake, "click #2\nmove #4");
    assert_eq!(result.stopped, None);
    assert_eq!(fake.received().len(), 4);
}
