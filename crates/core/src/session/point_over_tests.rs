//! `move` and `scroll` at a point press nothing, so nobody is asked about
//! them. Over a disabled element they are refused, as by its number.
//!
//! 540,210 is on #2 "Save draft", 640,210 on #3 "Send", and 740,210 on #5
//! "Archive", which is disabled (`point_press_tests`).

use super::fixtures::{MODES, batch, fake, session, stop_code};
use super::own_input_tests;
use super::point_fixtures::{Desk, picture, pictured, run_pictured};
use crate::config::{Allow, Drive};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;

#[test]
fn a_move_and_the_wheel_over_a_disabled_element_are_refused_by_point_as_by_number() {
    for (point, number) in [
        ("move 740,210", "move #5"),
        ("scroll 740,210 down", "scroll #5 down"),
        ("scroll 740,210 up 9", "scroll #5 up 9"),
    ] {
        for mode in MODES {
            for (line, where_to) in [(point, "the element at the point 740,210"), (number, "#5")] {
                let mut desk = Desk::new();
                let result = run_pictured(mode, &mut desk, line);
                let disabled = format!("{where_to} is disabled");
                assert_eq!(
                    result.stopped.map(|stop| stop.error),
                    Some(Error::new(ErrorCode::Refused, disabled)),
                    "{mode:?}: {line}"
                );
                assert!(desk.fake.received().is_empty(), "{mode:?}: {line}");
                assert!(desk.fake.asked().is_empty(), "{mode:?}: {line}");
            }
        }
    }
}

#[test]
fn a_move_and_the_wheel_press_nothing_and_are_not_asked_about() {
    // Not over a button named with a risk word, and not on a desktop that
    // cannot say what is there, where nothing says that it is disabled.
    let lines = "move 540,210\nmove 640,210\nscroll 640,210 down\nmove 1000,500";
    for blind in [false, true] {
        let mut desk = Desk::new();
        desk.blind = blind;
        let result = run_pictured(Mode::Drive, &mut desk, lines);
        assert_eq!(result.stopped, None);
        // Each is a move, and the wheel turns after its own.
        assert_eq!(desk.fake.received().len(), 5);
        assert!(desk.fake.asked().is_empty());
    }
    let mut desk = Desk::new();
    desk.blind = true;
    let result = run_pictured(Mode::Drive, &mut desk, "move 740,210");
    assert_eq!(result.stopped, None);
}

#[test]
fn what_is_at_each_point_of_a_line_is_read_once() {
    for (line, reads) in [
        ("move 540,210", 1),
        ("scroll 540,210 down", 1),
        // The real button is down only after one more look at each end,
        // and that of a drag comes up after another at its end.
        ("click 540,210", 2),
        ("drag 540,210 520,205", 5),
        ("click #2", 1),
        ("drag #2 540,210", 4),
        ("move #2", 0),
    ] {
        let mut desk = Desk::new();
        let result = run_pictured(Mode::Drive, &mut desk, line);
        assert_eq!((result.stopped, desk.asked_at), (None, reads), "{line}");
    }
}

/// With `drive.allow = "ask"`: a line that cannot run is no reason to ask
/// the person for their mouse.
#[test]
fn nobody_is_asked_for_the_mouse_to_move_it_over_a_disabled_element() {
    let ask = Drive {
        allow: Allow::Ask,
        ..Drive::default()
    };
    for (line, code, asked) in [
        ("move 740,210", ErrorCode::Refused, 0),
        ("move 540,210", ErrorCode::NeedsDrive, 1),
    ] {
        let mut fake = fake();
        let mut session = session(Mode::Auto).with_person(&ask);
        let (number, _) = session.observe(&mut fake).unwrap();
        session.pictured(picture(1200, 600));
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        assert_eq!(stop_code(&result), Some(code), "{line}");
        assert_eq!(fake.asked().len(), asked, "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
}

#[test]
fn the_wheel_on_the_agents_own_desktop_goes_by_the_same_rule() {
    let mut desk = fake();
    let stopped = own_input_tests::run(&mut desk, "scroll 740,210 down");
    assert_eq!(stopped, Some(ErrorCode::Refused));
    assert!(own_input_tests::untouched(&desk));
    let mut desk = fake();
    let stopped = own_input_tests::run(&mut desk, "scroll 640,210 down");
    assert_eq!(stopped, None);
    assert!(!own_input_tests::untouched(&desk) && desk.asked().is_empty());
}

/// Background mode turns no wheel at a point on the person's desktop, and
/// says so of any element that is not disabled.
#[test]
fn background_mode_still_needs_drive_for_the_wheel_at_a_point() {
    let mut desk = Desk::new();
    let (mut session, number) = pictured(Mode::Background, &mut desk, picture(1200, 600));
    let lines = batch("scroll 640,210 down");
    let result = session.run(&mut desk, number, &lines).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive));
}
