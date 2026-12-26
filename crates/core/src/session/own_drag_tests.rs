//! `drag` on the agent's own desktop: judged at both ends, posted in
//! steps, and the button let go however it ends.

use std::time::Duration;

use super::fixtures::{WINDOW, batch, fake, fake_with, show, tree_with, window};
use super::own_input_tests::{observed, posted, run, untouched};
use super::own_mouse_tests::holding;
use super::point_fixtures::{Change, Desk};
use super::stop_key_tests::{moments, quiet};
use crate::config::Drive;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, DragPart, Posted, RawElement, Window, WindowHandle};

/// The parts of the one drag that was posted, with the point of each.
fn parts(fake: &FakePlatform) -> Vec<(DragPart, (i32, i32))> {
    let part = |what: Posted| {
        let Posted::Drag { x, y, part } = what else {
            panic!("{what:?} was posted");
        };
        (part, (x, y))
    };
    posted(fake).into_iter().map(part).collect()
}

/// Holds that the button went down once, first, and up once, last, with
/// `end`: the release that drops where the drag had got to, or the letting
/// go, which takes the pointer back to where the button went down, since an
/// app can drop on what the last move was over. Gives the point the drag had
/// got to.
fn ended(fake: &FakePlatform, end: DragPart) -> (i32, i32) {
    let parts = parts(fake);
    let ends = [DragPart::Release, DragPart::LetGo];
    let up = parts.iter().filter(|(part, _)| ends.contains(part)).count();
    let down = parts.iter().filter(|(part, _)| *part == DragPart::Press);
    assert_eq!((down.count(), up), (1, 1));
    let (first, start) = parts[0];
    assert_eq!(first, DragPart::Press);
    let [.., (_, before), (last, at)] = parts[..] else {
        panic!("the button is still down: {parts:?}");
    };
    assert_eq!(last, end, "{parts:?}");
    let up = if end == DragPart::LetGo {
        start
    } else {
        before
    };
    assert_eq!(at, up, "{parts:?}");
    before
}

#[test]
fn a_drag_is_posted_in_steps_from_the_first_place_to_the_second() {
    // #2 has its middle at 140,210, and the pixel 10,10 is -390,10.
    for (line, from, to) in [
        ("drag #2 #4", (140, 210), (200, 115)),
        ("drag 540,210 10,10", (140, 210), (-390, 10)),
        ("drag #2 10,10", (140, 210), (-390, 10)),
    ] {
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), None, "{line}");
        assert_eq!(parts(&fake)[0], (DragPart::Press, from), "{line}");
        assert_eq!(ended(&fake, DragPart::Release), to, "{line}");
        assert!(parts(&fake).len() > 4, "{line} jumped");
        assert!(fake.received().is_empty() && fake.asked().is_empty());
    }
}

#[test]
fn a_drag_goes_at_the_speed_the_config_gives_the_pointer() {
    let steps = |pointer_speed| {
        let mut fake = fake();
        let (session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let mut session = session.with_person(&Drive {
            pointer_speed,
            ..Drive::default()
        });
        let ran = session.run(&mut fake, number, &batch("drag 100,10 100,590"));
        assert_eq!(ran.unwrap().stopped, None);
        ended(&fake, DragPart::Release);
        parts(&fake).len()
    };
    // 0 is a jump for a line of drive mode, and the usual speed for a drag.
    assert_eq!(steps(0), steps(1500));
    assert!(steps(700) > steps(0), "slower, so in more steps");
    assert!(steps(20_000) < steps(0));
}

#[test]
fn both_ends_are_judged_with_one_question() {
    for line in ["drag #3 #2", "drag #2 #3", "drag 540,210 640,210"] {
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), Some(ErrorCode::NeedsConfirm));
        assert_eq!(fake.asked().len(), 1, "{line}");
        assert!(untouched(&fake), "{line}");
        fake.answer(Answer::Yes);
        assert_eq!(run(&mut fake, line), None, "{line}");
        ended(&fake, DragPart::Release);
    }
    // "Archive" is disabled: nothing is dragged from it or to it.
    for line in ["drag #5 #2", "drag #2 #5"] {
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), Some(ErrorCode::Refused), "{line}");
        assert!(untouched(&fake), "{line}");
    }
}

/// Runs a long drag that `cut` cuts short, and gives what stopped it.
fn cut_short(cut: impl FnOnce(&mut FakePlatform)) -> (FakePlatform, Error) {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    cut(&mut fake);
    let ran = session.run(&mut fake, number, &batch("drag #2 10,10"));
    let stop = ran.unwrap().stopped.expect("the drag was cut short");
    (fake, stop.error)
}

#[test]
fn a_drag_cut_short_lets_the_button_go_and_drops_nothing() {
    // The person is no longer shown the desktop after a few steps.
    let (fake, error) = cut_short(|fake| fake.lose_shown_after(5));
    let (x, y) = ended(&fake, DragPart::LetGo);
    assert_ne!((x, y), (-390, 10), "it had not come to its end");
    assert_eq!(error.code, ErrorCode::Refused);
    let said = format!("cut short at the screen point {x},{y}, and the pointer went back");
    assert!(error.message.contains(&said), "{error}");
}

/// Whichever call to the platform fails, a press that went out is followed
/// by its release: the post of a move and of the release itself included.
#[test]
fn a_platform_that_fails_anywhere_in_a_drag_leaves_no_button_down() {
    let (mut pressed, mut whole) = (0, 0);
    for calls in 0..400 {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        fake.fail_after(calls, Error::new(ErrorCode::Io, "gone"));
        let ran = session.run(&mut fake, number, &batch("drag #2 #4"));
        let went_down = parts(&fake)
            .first()
            .is_some_and(|first| first.0 == DragPart::Press);
        if went_down {
            pressed += 1;
        }
        // What fails after the drag is the look at the window.
        let ran_whole = ran.unwrap().stopped.is_none();
        whole += usize::from(ran_whole);
        if ran_whole {
            ended(&fake, DragPart::Release);
        } else if went_down {
            ended(&fake, DragPart::LetGo);
        }
    }
    assert!(
        pressed > whole && whole > 0,
        "{pressed} pressed, {whole} ran whole"
    );
}

#[test]
fn the_stop_key_ends_a_drag_between_two_steps_and_the_button_goes_up() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    // One look before the line, one when it has passed its checks, and
    // then one before each step after the press: the third step's stops.
    quiet(&mut fake, 4);
    fake.press(&moments([0, 100]));
    let ran = session.run(&mut fake, number, &batch("drag #2 10,10"));
    let stop = ran.unwrap().stopped.expect("the person stopped it");
    assert!(stop.error.message.contains("stop key"), "{stop:?}");
    assert!(session.stopped());
    assert_eq!(parts(&fake).len(), 4, "a press, two moves and the release");
    ended(&fake, DragPart::LetGo);
}

/// A window that comes over the end ends the drag at the next step.
#[test]
fn a_window_over_the_end_stops_a_drag_on_its_way() {
    let (fake, error) = {
        let mut desk = Desk::new();
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
        desk.answers = Some(|fake| {
            fake.set_covers(&[Bounds {
                x: -400,
                y: 0,
                width: 30,
                height: 30,
            }]);
        });
        let ran = session.run(&mut desk, number, &batch("drag #2 10,10"));
        let stop = ran.unwrap().stopped.expect("the end was covered");
        (desk.fake, stop.error)
    };
    assert_eq!(error.code, ErrorCode::Refused, "{error}");
    assert_eq!(ended(&fake, DragPart::LetGo), (140, 210), "{error}");
}

/// The app can answer the press with something else at the end.
#[test]
fn the_end_is_judged_again_before_the_button_goes_up_on_it() {
    // "To" by its number, and at a pixel.
    for line in ["drag #2 #4", "drag 540,210 600,115"] {
        let run = |answers: Change| {
            let mut desk = Desk::new();
            let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
            desk.answers = Some(answers);
            let ran = session.run(&mut desk, number, &batch(line)).unwrap();
            assert!(desk.fake.asked().is_empty(), "{line}");
            (desk.fake, ran.stopped.map(|stop| stop.error))
        };
        let (fake, stopped) = run(|fake| show(fake, holding("To", "Delete here", (200, 115))));
        let error = stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(error.code, ErrorCode::Refused, "{line}: {error}");
        for said in ["went back to its start", "button \"Delete here\""] {
            assert!(error.message.contains(said), "{line}: {error}");
        }
        assert_eq!(ended(&fake, DragPart::LetGo), (200, 115), "{line}");

        let (fake, stopped) = run(|fake| show(fake, holding("To", "Apples", (200, 115))));
        assert_eq!(stopped, None, "{line}");
        assert_eq!(ended(&fake, DragPart::Release), (200, 115), "{line}");
    }
}

/// A page that is busy when the button goes down says for a while what was
/// at the end before.
#[test]
fn an_app_that_answers_the_press_late_is_not_dropped_on() {
    let mut fake = fake();
    let (session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let mut session = session.with_pause(fake.sleeper());
    let late = fake.slept() + Duration::from_millis(450);
    fake.set_window_after(late, window(), holding("To", "Delete here", (200, 115)));
    let ran = session.run(&mut fake, number, &batch("drag #2 #4"));
    let stop = ran.unwrap().stopped.expect("the end is another one");
    assert_eq!(stop.error.code, ErrorCode::Refused, "{stop:?}");
    ended(&fake, DragPart::LetGo);
}

#[test]
fn a_drag_from_one_window_to_another_is_refused_unasked() {
    let mut root = RawElement::new(super::fixtures::handle(20), Role::Window, "Confirm");
    let bounds = Bounds {
        x: 700,
        y: 500,
        width: 300,
        height: 200,
    };
    root.bounds = Some(bounds);
    let mut send = RawElement::new(super::fixtures::handle(21), Role::Button, "Send now");
    send.bounds = Some(Bounds {
        height: 20,
        ..bounds
    });
    root.children = vec![send];
    let dialog = Window {
        handle: WindowHandle(8),
        bounds,
        ..window()
    };
    let mut fake = fake_with(tree_with("Save draft", |_| {}));
    fake.set_owned(WINDOW, dialog, root);
    // #1 and #2 are the dialog and its button, #4 is "Save draft".
    for line in [
        "drag #2 #4",
        "drag #4 #2",
        "drag #2 540,210",
        r#"drag #2 "Save draft""#,
        r#"drag "Send now" "Save draft""#,
    ] {
        assert_eq!(run(&mut fake, line), Some(ErrorCode::NeedsDrive), "{line}");
        assert!(untouched(&fake) && fake.asked().is_empty(), "{line}");
    }
}
