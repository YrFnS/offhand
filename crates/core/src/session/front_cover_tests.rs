//! Drive mode posts nothing at an element that another window covers,
//! whoever made that window, and a menu or a list of the session's own
//! window covers nothing of it.

use super::auto_tests::allow;
use super::cut_tests::DRAG_CUT;
use super::dialog_tests::Desk;
use super::fixtures::{WINDOW, batch, fake, run, session, stop_code};
use super::point_fixtures::{LEFT_DOWN, LEFT_UP, run_pictured, to};
use crate::config::Allow;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::Answer;
use crate::platform::fake::Received;

/// Over #2, "Save draft", and its middle, 140,210, alone.
const OVER_SAVE: Bounds = Bounds {
    x: 100,
    y: 200,
    width: 80,
    height: 20,
};

/// Over #4, "To", and its middle, 200,115.
const OVER_THE_FIELD: Bounds = Bounds {
    x: 100,
    y: 100,
    width: 200,
    height: 30,
};

fn covered(id: u32) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "#{id} does not show at its middle, where the pointer goes: another window is on top \
             there, or the place is off the screen. Act on a dialog or a menu of the session's \
             window first; move the window of another program, or the session's, out of the way"
        ),
    )
}

/// What `lines` stop with in drive mode on `desk`, and what was posted.
fn posted(desk: &mut Desk, lines: &str) -> (Option<Error>, Vec<Received>) {
    let result = run(Mode::Drive, desk, lines);
    let stopped = result.stopped.map(|stop| stop.error);
    (stopped, desk.fake.received().to_vec())
}

#[test]
fn an_element_another_window_covers_is_refused_for_every_use_of_the_pointer() {
    for line in [
        "click #2",
        r#"click button "Save draft""#,
        "click #2 right",
        "click #2 double",
        "click #2 ctrl",
        "move #2",
        "scroll #2 down",
        // Both ends are looked at before the button goes down.
        "drag #2 #4",
        "drag #4 #2",
    ] {
        let mut desk = Desk::new(fake());
        desk.fake.set_covers(&[OVER_SAVE]);
        let stopped = (Some(covered(2)), Vec::new());
        assert_eq!(posted(&mut desk, line), stopped, "{line}");
    }
    // The other end of a drag is a point.
    for line in ["drag #2 640,310", "drag 640,310 #2"] {
        let mut fake = fake();
        fake.set_covers(&[OVER_SAVE]);
        let stopped = run_pictured(Mode::Drive, &mut fake, line).stopped;
        assert_eq!(stopped.map(|stop| stop.error), Some(covered(2)), "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
}

#[test]
fn an_element_that_shows_is_clicked_and_so_is_one_where_no_desktop_can_say() {
    let click = [to(140, 210), LEFT_DOWN, LEFT_UP];
    // No window on top of it, and one that ends a point above its middle.
    let above = Bounds {
        height: 10,
        ..OVER_SAVE
    };
    for covers in [&[][..], &[above]] {
        let mut desk = Desk::new(fake());
        desk.fake.set_covers(covers);
        assert_eq!(posted(&mut desk, "click #2"), (None, click.to_vec()));
    }
    let cannot_say = &mut Desk::new(fake());
    assert_eq!(posted(cannot_say, "click #2"), (None, click.to_vec()));
}

#[test]
fn a_list_the_window_has_open_is_no_cover() {
    let mut desk = Desk::new(fake());
    desk.fake.set_covers(&[OVER_SAVE]);
    desk.popup = Some((WINDOW, OVER_SAVE));
    let click = vec![to(140, 210), LEFT_DOWN, LEFT_UP];
    assert_eq!(posted(&mut desk, "click #2"), (None, click));
}

/// Runs `line` while another window comes over `over` once `events` went out,
/// and gives what was posted. The line ends with the element `id` covered.
fn cut_by(events: usize, over: Bounds, line: &str, id: u32) -> Vec<Received> {
    let mut desk = Desk::new(fake());
    desk.covers_after = Some((events, over));
    let (stopped, posted) = posted(&mut desk, line);
    let error = stopped.expect("the line was refused");
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(error.message.ends_with(&covered(id).message), "{error}");
    posted
}

#[test]
fn a_window_that_comes_before_the_press_gets_none_of_it() {
    // The pointer is there, and then a window is on top of the button.
    let moved = [to(140, 210)];
    assert_eq!(cut_by(1, OVER_SAVE, "click #2", 2), moved);
    // Between the two presses of a double click.
    let once = [to(140, 210), LEFT_DOWN, LEFT_UP];
    assert_eq!(cut_by(3, OVER_SAVE, "click #2 double", 2), once);
}

#[test]
fn what_a_press_opens_over_its_own_element_ends_no_line() {
    // A menu that no window of the app names as its own, as the button goes
    // down on what opens it: the click has been made.
    let mut desk = Desk::new(fake());
    desk.covers_after = Some((2, OVER_SAVE));
    let click = vec![to(140, 210), LEFT_DOWN, LEFT_UP];
    assert_eq!(posted(&mut desk, "click #2"), (None, click));
    // The picture an app shows under the pointer of what is dragged, where
    // the drag began and where it ends.
    let end = [to(198, 117), to(199, 116), to(200, 115)];
    let drag = [&[to(140, 210), LEFT_DOWN], &end[..], &[LEFT_UP]].concat();
    for (events, over) in [(2, OVER_SAVE), (5, OVER_THE_FIELD)] {
        let mut desk = Desk::new(fake());
        desk.covers_after = Some((events, over));
        assert_eq!(posted(&mut desk, "drag #2 #4"), (None, drag.clone()));
    }
}

#[test]
fn a_window_that_comes_over_the_end_of_a_drag_gets_no_drop() {
    // The button is let go where it went down.
    let left = [to(140, 210), LEFT_DOWN, LEFT_UP];
    assert_eq!(cut_by(2, OVER_THE_FIELD, "drag #2 #4", 4), left);
}

/// What a drag from #2 to #4 has posted when a window came over #4 after
/// the first `moves` of its two short ones: those, then the pointer back
/// where the button went down, and the button let go there.
fn back_after(moves: usize) -> Vec<Received> {
    let short = [to(198, 117), to(199, 116)];
    let (held, back) = ([to(140, 210), LEFT_DOWN], [to(140, 210), LEFT_UP]);
    [&held[..], &short[..moves], &back].concat()
}

#[test]
fn a_window_that_comes_over_the_end_while_a_drag_rests_gets_no_drop_either() {
    // The drag rests with the button down, and a window that takes no
    // keyboard can come meanwhile.
    for moves in [1, 2] {
        let left = cut_by(2 + moves, OVER_THE_FIELD, "drag #2 #4", 4);
        assert_eq!(left, back_after(moves), "{moves}");
        // The end as a pixel is held to the same. This desktop names
        // nothing at a point, which the person says yes to.
        let mut desk = Desk::new(fake());
        desk.fake.answer(Answer::Yes);
        desk.covers_after = Some((2 + moves, OVER_THE_FIELD));
        let result = run_pictured(Mode::Drive, &mut desk, "drag #2 600,115");
        assert_eq!(stop_code(&result), Some(ErrorCode::Refused), "{moves}");
        assert_eq!(desk.fake.received(), back_after(moves), "{moves}");
    }
}

#[test]
fn a_pointer_the_person_has_moved_is_not_taken_back() {
    // Their hand has it elsewhere when the drag is cut: the button comes up
    // there, and nothing moves the pointer again.
    let mut desk = Desk::new(fake());
    desk.covers_after = Some((3, OVER_THE_FIELD));
    desk.hand = Some((500, 300));
    let (stopped, posted) = posted(&mut desk, "drag #2 #4");
    let error = stopped.expect("the line was refused");
    assert_eq!(error.message, format!("{DRAG_CUT}{}", covered(4).message));
    let left = [to(140, 210), LEFT_DOWN, to(198, 117), LEFT_UP];
    assert_eq!(posted, left);
    // A desktop that cannot say where the pointer is may have it in their
    // hand as well: it is left alone there too.
    let mut desk = Desk::new(fake());
    desk.covers_after = Some((3, OVER_THE_FIELD));
    desk.blind = true;
    let (stopped, posted) = self::posted(&mut desk, "drag #2 #4");
    let error = stopped.expect("the line was refused");
    assert_eq!(error.message, format!("{DRAG_CUT}{}", covered(4).message));
    assert_eq!(posted, left);
}

#[test]
fn auto_presses_a_covered_button_behind_and_asks_nobody_for_the_mouse() {
    let mut desk = Desk::new(fake());
    desk.fake.set_covers(&[OVER_SAVE]);
    // A plain click needs no pointer.
    assert_eq!(stop_code(&run(Mode::Auto, &mut desk, "click #2")), None);
    assert!(matches!(desk.fake.received(), [Received::Action(..)]));
    // This one does. No answer is scripted, so a question would be `io`.
    let mut desk = Desk::new(fake());
    desk.fake.set_covers(&[OVER_SAVE]);
    let mut session = session(Mode::Auto).with_person(&allow(Allow::Ask));
    let (number, _) = session.observe(&mut desk).unwrap();
    let lines = batch("click #2 right");
    let result = session.run(&mut desk, number, &lines).unwrap();
    assert_eq!(result.stopped.map(|stop| stop.error), Some(covered(2)));
    assert!(desk.fake.asked().is_empty());
    assert!(desk.fake.received().is_empty());
}
