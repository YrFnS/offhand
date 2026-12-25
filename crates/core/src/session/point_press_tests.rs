//! A press of a mouse button on a point is judged on the element the
//! platform names there, as a press on a numbered element is, and waits
//! for the person at the machine where nothing is named.
//!
//! A pixel `x,y` of the fixture's picture is the screen point `x - 400,
//! y`: 540,210 is on #2 "Save draft", 640,210 on #3 "Send", 740,210 on #5
//! "Archive", which is disabled, 540,150 on #8 "Password", and 1000,500
//! on nothing but the window.

use super::Session;
use super::fixtures::{MODES, SCROLL, WINDOW, batch, fake, fake_with, stop_code, tree, tree_with};
use super::point_fixtures::{Desk, LEFT_DOWN, LEFT_UP, picture, pictured, run_pictured, to};
use crate::config::{Actions, Config, Limits};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, ElementHandle, RawElement};

/// What every `needs_confirm` after a question tells the caller to do.
const WHAT_TO_DO: &str = " Tell the person, and do not try to reach the same end another way.";
const SEND: &str = "\"Send\" matches the risk word `send`";
const SAVE: &str = "\"Save draft\" matches no risk word";

fn unknown(point: &str) -> String {
    format!("nothing says what is at the point {point}, so a press there cannot be judged")
}

/// Asserts that `line`, run alone on `fake` in every mode, stops with
/// `code` and `message`, with nothing posted. Nobody answers a question.
/// Background mode presses at no point and drags nothing here, so a line
/// that waits for the person elsewhere is `needs_drive` there, unasked.
fn stops(fake: impl Fn() -> FakePlatform, line: &str, code: ErrorCode, message: &str) {
    for mode in MODES {
        let mut fake = fake();
        let result = run_pictured(mode, &mut fake, line);
        if (mode, code) == (Mode::Background, ErrorCode::NeedsConfirm) {
            assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{line}");
            assert!(fake.asked().is_empty() && fake.received().is_empty());
            continue;
        }
        let stopped = result.stopped.map(|stop| stop.error);
        // A dry run gives the gate's reason as it is.
        let message = if code == ErrorCode::NeedsConfirm && mode != Mode::DryRun {
            format!(
                "Nobody at the machine answered within 30000 ms. The line was stopped for: {message}.{WHAT_TO_DO}"
            )
        } else {
            message.to_owned()
        };
        assert_eq!(stopped, Some(Error::new(code, message)), "{mode:?}: {line}");
        assert!(fake.received().is_empty(), "{mode:?}: {line}");
    }
}

/// What drive mode posts for `lines`, which nobody is asked about.
fn posts_unasked(platform: &mut Desk, lines: &str) -> Vec<crate::platform::fake::Received> {
    let result = run_pictured(Mode::Drive, platform, lines);
    assert_eq!(result.stopped, None, "{lines}");
    assert!(platform.fake.asked().is_empty(), "{lines}");
    platform.fake.received().to_vec()
}

#[test]
fn a_press_on_a_point_is_judged_on_the_element_there() {
    let click = |x, y| [to(x, y), LEFT_DOWN, LEFT_UP];
    assert_eq!(
        posts_unasked(&mut Desk::new(), "click 540,210"),
        click(140, 210)
    );
    // The window itself is an element, with the window's name.
    assert_eq!(
        posts_unasked(&mut Desk::new(), "click 1000,500 right double").len(),
        5
    );
    // A click on a password field types nothing, and is no more asked
    // about than `click #8`.
    assert_eq!(
        posts_unasked(&mut Desk::new(), "click 540,150\nclick #8").len(),
        6
    );

    stops(fake, "click 640,210", ErrorCode::NeedsConfirm, SEND);
    stops(fake, "click 640,210 middle", ErrorCode::NeedsConfirm, SEND);
    // On a yes the press goes to the point, and the person was shown the
    // element the platform named there.
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let result = run_pictured(Mode::Drive, &mut fake, "click 640,210");
    assert_eq!(result.stopped, None);
    assert_eq!(fake.received(), click(240, 210));
    let (question, _) = &fake.asked()[0];
    let shown = format!("Command: click 640,210\nElement: button \"Send\"\nReason: {SEND}");
    assert!(question.ends_with(&shown), "{question}");
}

#[test]
fn a_title_bar_button_is_caught_at_a_point_as_it_is_by_its_number() {
    // A window frame as Windows lists one: its buttons are elements with
    // names. #9 is "Minimise" and #10 is "Close", whose middles are the
    // pixels 1120,15 and 1170,15. The rules are the default ones.
    let framed = || {
        let button = |handle, name: &str, x| {
            let mut button = RawElement::new(ElementHandle(handle), Role::Button, name);
            button.bounds = Some(Bounds {
                x,
                y: 0,
                width: 40,
                height: 30,
            });
            button.capabilities.press = true;
            button
        };
        let mut tree = tree();
        tree.children.push(button(90, "Minimise", 700));
        tree.children.push(button(100, "Close", 750));
        fake_with(tree)
    };
    let run = |mode: Mode, line: &str| {
        let mut fake = framed();
        let rules = Config::default().risk_rules().unwrap();
        let actions = Actions {
            scroll_amount: SCROLL,
        };
        let mut session =
            Session::new(WINDOW, mode, rules, Limits::default(), actions).with_pause(|_| {});
        let (number, _) = session.observe(&mut fake).unwrap();
        session.pictured(picture(1200, 600));
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        (result.stopped.map(|stop| stop.error), fake)
    };
    let close = Error::new(
        ErrorCode::NeedsConfirm,
        "\"Close\" matches the risk word `close`",
    );
    for line in ["click #10", "click 1170,15", "click 1170,15 double"] {
        let (stopped, fake) = run(Mode::DryRun, line);
        assert_eq!(stopped.as_ref(), Some(&close), "{line}");
        // In drive mode the person is asked, and nobody answers.
        let (stopped, fake_driven) = run(Mode::Drive, line);
        assert_eq!(
            stopped.map(|error| error.code),
            Some(ErrorCode::NeedsConfirm)
        );
        assert_eq!(fake_driven.asked().len(), 1, "{line}");
        assert!(fake.received().is_empty() && fake_driven.received().is_empty());
    }
    for line in ["click #9", "click 1120,15"] {
        let (stopped, fake) = run(Mode::Drive, line);
        assert_eq!(stopped, None, "{line}");
        assert_eq!(fake.received(), [to(720, 15), LEFT_DOWN, LEFT_UP], "{line}");
        assert!(fake.asked().is_empty(), "{line}");
    }
}

#[test]
fn a_press_where_nothing_is_named_waits_for_the_person() {
    // A desktop that cannot say what is at a point.
    for mode in MODES {
        let mut desk = Desk::new();
        desk.blind = true;
        let result = run_pictured(mode, &mut desk, "click 540,210");
        let code = match mode {
            Mode::Background => ErrorCode::NeedsDrive,
            Mode::DryRun | Mode::Auto | Mode::Drive => ErrorCode::NeedsConfirm,
        };
        assert_eq!(stop_code(&result), Some(code), "{mode:?}");
        assert!(desk.fake.received().is_empty(), "{mode:?}");
    }
    // One that names no element of the window there: the window's own
    // element has no place on screen, so nothing is at an empty pixel.
    let bare = || {
        let mut tree = tree();
        tree.bounds = None;
        fake_with(tree)
    };
    let nothing = unknown("1000,500");
    stops(bare, "click 1000,500", ErrorCode::NeedsConfirm, &nothing);
    // One that fails to answer. A dry run asks four things: the window's
    // elements, the windows, which window shows, and what is there.
    let mut fake = fake();
    fake.fail_after(3, Error::new(ErrorCode::Io, "the desktop did not answer"));
    let result = run_pictured(Mode::DryRun, &mut fake, "click 540,210");
    let stopped = result.stopped.map(|stop| stop.error);
    let unjudged = Error::new(ErrorCode::NeedsConfirm, unknown("540,210"));
    assert_eq!(stopped, Some(unjudged));

    // On a yes the press goes to the point, and the question names no
    // element.
    let mut desk = Desk::new();
    desk.blind = true;
    desk.fake.answer(Answer::Yes);
    let result = run_pictured(Mode::Drive, &mut desk, "click 540,210");
    assert_eq!(result.stopped, None);
    assert_eq!(desk.fake.received(), [to(140, 210), LEFT_DOWN, LEFT_UP]);
    let (question, _) = &desk.fake.asked()[0];
    let shown = format!("Command: click 540,210\nReason: {}", unknown("540,210"));
    assert!(question.ends_with(&shown), "{question}");
}

#[test]
fn a_move_and_the_wheel_press_nothing_and_are_not_asked_about() {
    // Not over a button named with a risk word, not over a disabled one,
    // and not on a desktop that cannot say what is there.
    let mut desk = Desk::new();
    desk.blind = true;
    let lines = "move 640,210\nscroll 640,210 down\nmove 740,210";
    assert_eq!(posts_unasked(&mut desk, lines).len(), 4);
    // What is there is not read for them, and is read once for each end
    // of a line that presses.
    assert_eq!(desk.asked_at, 0);
    let mut desk = Desk::new();
    posts_unasked(
        &mut desk,
        "click 540,210\ndrag 540,210 520,205\ndrag #2 540,210",
    );
    assert_eq!(desk.asked_at, 4);
}

#[test]
fn a_press_on_a_disabled_element_at_a_point_is_refused() {
    let disabled = "the element at the point 740,210 is disabled";
    stops(fake, "click 740,210", ErrorCode::Refused, disabled);
    // At either end of a drag.
    stops(fake, "drag 540,210 740,210", ErrorCode::Refused, disabled);
    stops(fake, "drag 740,210 540,210", ErrorCode::Refused, disabled);
    // The gate comes first, as for a numbered element.
    let send_off = || fake_with(tree_with("Send", |send| send.state.enabled = false));
    stops(send_off, "click 640,210", ErrorCode::NeedsConfirm, SEND);
    // And a yes to a drag does not post it onto a disabled element.
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let result = run_pictured(Mode::Drive, &mut fake, "drag 640,210 740,210");
    let stopped = result.stopped.map(|stop| stop.error);
    assert_eq!(stopped, Some(Error::new(ErrorCode::Refused, disabled)));
    assert!(fake.received().is_empty());
}

#[test]
fn a_drag_on_points_is_judged_at_both_ends() {
    let posted = posts_unasked(&mut Desk::new(), "drag 540,210 520,205");
    assert_eq!(posted, [to(140, 210), LEFT_DOWN, to(120, 205), LEFT_UP]);
    // The reason says what is at each end, whichever needs the yes.
    let starts = format!("{SEND}; where the drag ends, {SAVE}");
    let ends = format!("{SAVE}; where the drag ends, {SEND}");
    for (line, reason) in [
        ("drag 640,210 540,210", &starts),
        ("drag 640,210 #2", &starts),
        ("drag 540,210 640,210", &ends),
        ("drag #2 640,210", &ends),
        ("drag 540,210 #3", &ends),
    ] {
        stops(fake, line, ErrorCode::NeedsConfirm, reason);
    }
    // Each end that nothing is named at is asked about.
    let mut desk = Desk::new();
    desk.blind = true;
    let result = run_pictured(Mode::DryRun, &mut desk, "drag #2 540,210");
    let reason = format!("{SAVE}; where the drag ends, {}", unknown("540,210"));
    assert_eq!(
        result.stopped.map(|stop| stop.error),
        Some(Error::new(ErrorCode::NeedsConfirm, reason))
    );
}

/// The text inside a payment card's field, where a point can land on it.
#[test]
fn the_reason_for_a_drag_does_not_repeat_a_number_at_a_point() {
    let on_a_number = || {
        fake_with(tree_with("Save draft", |save| {
            save.role = Role::Text;
            save.name = "4111 1111 1111 1111".to_owned();
        }))
    };
    let reason = format!("{SEND}; where the drag ends, \"\" matches no risk word");
    let line = "drag 640,210 540,210";
    stops(on_a_number, line, ErrorCode::NeedsConfirm, &reason);
}

/// What the person is shown of `line` in drive mode on `fake`, from the
/// command on. Nobody answers: nothing is posted, and the result carries
/// the reason they were shown.
fn shown_of(mut fake: FakePlatform, line: &str) -> String {
    let result = run_pictured(Mode::Drive, &mut fake, line);
    assert!(fake.received().is_empty(), "{line}");
    let [(question, _)] = fake.asked() else {
        panic!("{line} asks once, not {} times", fake.asked().len());
    };
    let (_, shown) = question.split_once("\n\n").expect("offhand's words first");
    let (_, reason) = shown.split_once("\nReason: ").expect("a reason");
    let unanswered = format!(
        "Nobody at the machine answered within 30000 ms. The line was stopped for: {reason}.{WHAT_TO_DO}"
    );
    let stopped = result.stopped.map(|stop| stop.error);
    assert_eq!(
        stopped,
        Some(Error::new(ErrorCode::NeedsConfirm, unanswered)),
        "{line}"
    );
    shown.to_owned()
}

#[test]
fn the_one_question_about_a_drag_names_both_ends() {
    // A risky start and a risky end.
    let bin = fake_with(tree_with("Save draft", |save| {
        save.name = "Delete all".to_owned();
    }));
    assert_eq!(
        shown_of(bin, "drag 640,210 540,210"),
        format!(
            "Command: drag 640,210 540,210\n\
             Element: button \"Send\"\n\
             Where the drag ends: button \"Delete all\"\n\
             Reason: {SEND}; where the drag ends, \"Delete all\" matches the risk word `delete`"
        )
    );
    // A harmless start, and an end the platform names nothing at.
    let mut bare = tree();
    bare.bounds = None;
    assert_eq!(
        shown_of(fake_with(bare), "drag 540,210 1000,500"),
        format!(
            "Command: drag 540,210 1000,500\n\
             Element: button \"Save draft\"\n\
             Reason: {SAVE}; where the drag ends, {}",
            unknown("1000,500")
        )
    );
    // A risky start and a harmless end.
    assert_eq!(
        shown_of(fake(), "drag 640,210 540,210"),
        format!(
            "Command: drag 640,210 540,210\n\
             Element: button \"Send\"\n\
             Where the drag ends: button \"Save draft\"\n\
             Reason: {SEND}; where the drag ends, {SAVE}"
        )
    );
    // One yes is for both ends: nothing more is asked, and the drag runs.
    let mut bin = fake_with(tree_with("Save draft", |save| {
        save.name = "Delete all".to_owned();
    }));
    bin.answer(Answer::Yes);
    let result = run_pictured(Mode::Drive, &mut bin, "drag 640,210 540,210");
    assert_eq!(result.stopped, None);
    assert_eq!(bin.asked().len(), 1);
    assert_eq!(
        bin.received(),
        [to(240, 210), LEFT_DOWN, to(140, 210), LEFT_UP]
    );
}

/// Runs `line` in drive mode on a screen that becomes `next` once the
/// person has said yes, and returns what stopped it.
fn run_as_the_screen_becomes(next: RawElement, line: &str) -> (Option<Error>, Desk) {
    let mut desk = Desk::new();
    desk.fake.answer(Answer::Yes);
    let (mut session, number) = pictured(Mode::Drive, &mut desk, picture(1200, 600));
    desk.next = Some(next);
    let result = session.run(&mut desk, number, &batch(line)).unwrap();
    (result.stopped.map(|stop| stop.error), desk)
}

#[test]
fn a_yes_covers_the_element_that_was_at_the_point() {
    let stale = "the element the line acts on is no longer the one the person at the machine \
                 approved, so nothing ran; observe again";
    let renamed = tree_with("Send", |send| send.name = "Delete everything".to_owned());
    let gone = tree_with("Send", |send| send.bounds = None);
    let end_renamed = tree_with("Save draft", |save| save.name = "Send".to_owned());
    // Another element with the role and the name of the one that was
    // there, at another place that holds the point too.
    let other = |name: &str, x| {
        tree_with(name, |button| {
            button.handle = ElementHandle(990);
            button.bounds = button.bounds.map(|bounds| Bounds { x, ..bounds });
        })
    };
    for (next, line) in [
        (renamed, "click 640,210"),
        // The window's own element is there now, which is another one.
        (gone, "click 640,210"),
        (end_renamed, "drag 640,210 540,210"),
        (other("Send", 230), "click 640,210"),
        (other("Save draft", 130), "drag 640,210 540,210"),
    ] {
        let (stopped, desk) = run_as_the_screen_becomes(next, line);
        assert_eq!(stopped, Some(Error::new(ErrorCode::StaleRef, stale)));
        assert!(desk.fake.received().is_empty(), "{line}");
        assert_eq!(desk.fake.asked().len(), 1, "{line}");
    }
    // The same element there, as it is after the yes, takes the press.
    let (stopped, desk) = run_as_the_screen_becomes(tree(), "click 640,210");
    assert_eq!(stopped, None);
    assert_eq!(desk.fake.received().len(), 3);
}
