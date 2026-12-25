//! A click at a point on the agent's own desktop is posted at the pixel's
//! place in the session's window, or not at all. And `move`, which no message
//! makes there, says where the text of a tooltip is.

use super::fixtures::{batch, fake, session};
use super::own_input_tests::{observed, posted, run, untouched};
use super::point_fixtures::click;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Bounds;

#[test]
fn a_click_at_a_pixel_is_posted_inside_the_sessions_window() {
    // The fixture window starts at -400,0 and a pixel of its picture is a
    // screen point, so the pixel 10,10 is the point -390,10 of the window.
    let mut fake = fake();
    assert_eq!(run(&mut fake, "click 10,10"), None);
    assert_eq!(posted(&fake), [click(-390, 10)]);
    // What is there, the window itself, matches no risk word.
    assert!(fake.asked().is_empty());
}

#[test]
fn a_point_that_is_not_the_sessions_window_takes_no_click() {
    // A pixel the picture lacks: no pixel maps outside the window.
    for line in ["click 1200,10", "click 10,600"] {
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), Some(ErrorCode::InvalidCommand));
        assert!(untouched(&fake), "{line}");
    }
    // Another window on top of the session's, at the point.
    let mut fake = fake();
    let on_top = Bounds {
        x: -400,
        y: 0,
        width: 50,
        height: 50,
    };
    fake.set_covers(&[on_top]);
    assert_eq!(run(&mut fake, "click 10,10"), Some(ErrorCode::Refused));
    assert!(untouched(&fake));
    // Beside it the session's window shows, and takes the click.
    assert_eq!(run(&mut fake, "click 60,10"), None);
    assert_eq!(posted(&fake), [click(-340, 10)]);

    // A session that sent no picture has no pixel to name: no line runs.
    let mut fake = super::fixtures::fake();
    let mut session = session(Mode::Background).on_desktop(Desktop::Own).unwrap();
    let (number, _) = session.observe(&mut fake).unwrap();
    let ran = session.run(&mut fake, number, &batch("click 10,10"));
    assert_eq!(ran.expect_err("no picture").code, ErrorCode::StaleRef);
    assert!(untouched(&fake));
}

#[test]
fn a_move_is_refused_and_says_where_to_read_the_text_of_a_tooltip() {
    for line in ["move #2", "move button \"Save draft\"", "move 10,10"] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        let stop = result.stopped.expect(line);
        assert_eq!(stop.error.code, ErrorCode::NeedsDrive, "{line}");
        for part in [
            "no tooltip shows",
            "`observe` with `within` its number and `from` 0",
        ] {
            assert!(stop.error.message.contains(part), "{line}: {}", stop.error);
        }
        assert!(untouched(&fake), "{line}");
    }
}
