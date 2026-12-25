//! Background mode on the person's desktop asks them only about a line it
//! can run. One it never runs is `needs_drive` and nobody is asked, whatever
//! its names say; every other risky line waits for them as before.

use super::fixtures::{batch, fake, fake_with, handle, rules, run, session, stop_code, tree_with};
use super::point_fixtures::run_pictured;
use super::{BatchResult, Session};
use crate::config::{Actions, Allow, Drive, Limits, Safety};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::{Capabilities, Role};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, RawElement};

/// Lines with a risky name, address, key or point that background mode
/// never runs on the person's desktop. The pixel 640,210 is on "Send".
const NEVER: [&str; 13] = [
    "click #3 double",
    "click #3 right",
    "click #3 middle",
    "click #3 ctrl",
    "click button \"Send\" double",
    "click 640,210",
    "click 640,210 right",
    "drag #2 #3",
    "drag #3 #2",
    "drag #2 640,210",
    "open \"https://example.com/x\"",
    "key alt+f4",
    "key tab alt+f4",
];

/// `fake` with a person who says yes to whatever they are asked.
fn willing(mut fake: FakePlatform) -> FakePlatform {
    fake.answer(Answer::Yes);
    fake
}

/// The fixture tree with a "Send" that offers no press action.
fn unpressed() -> RawElement {
    tree_with("Send", |send| {
        send.role = Role::Text;
        send.capabilities = Capabilities::default();
    })
}

fn untouched(fake: &FakePlatform) -> bool {
    fake.received().is_empty() && fake.opened().is_empty() && FakePlatform::posted(fake).is_empty()
}

#[test]
fn a_line_background_mode_never_runs_asks_nobody() {
    for line in NEVER {
        let mut fake = willing(fake());
        let result = run_pictured(Mode::Background, &mut fake, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{line}");
        assert!(fake.asked().is_empty(), "{line}");
        assert!(untouched(&fake), "{line}");
    }
    let mut fake = willing(fake_with(unpressed()));
    let result = run(Mode::Background, &mut fake, "click #3");
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive));
    assert!(fake.asked().is_empty() && untouched(&fake));
}

/// The words are those of a line that needs no yes.
#[test]
fn it_says_why_as_it_does_of_a_harmless_line() {
    let said = |result: BatchResult| result.stopped.unwrap().error;
    for (risky, harmless) in [
        ("click #3 double", "click #2 double"),
        ("click 640,210", "click 540,210"),
        ("drag #2 #3", "drag #2 #4"),
        ("open \"https://example.com/x\"", "open \"Notes\""),
        ("key alt+f4", "key tab"),
    ] {
        let says = |line| said(run_pictured(Mode::Background, &mut fake(), line));
        assert_eq!(says(risky), says(harmless), "{risky}");
    }
}

#[test]
fn a_line_background_mode_can_run_waits_for_the_person_as_before() {
    let box_and_list = |tree: &mut RawElement| {
        tree.capabilities.toggle = true;
        tree.capabilities.expand = true;
        tree.capabilities.select = true;
    };
    let lines = [
        "click #3",
        "click button \"Send\"",
        "toggle #3",
        "select #3",
        "expand #3",
        "set #8 \"hunter2\"",
        "confirm \"Go on?\"",
    ];
    for line in lines {
        let screen = || fake_with(tree_with("Send", box_and_list));
        let mut said_yes = willing(screen());
        let result = run(Mode::Background, &mut said_yes, line);
        assert_eq!(result.stopped, None, "{line}");
        assert_eq!(said_yes.asked().len(), 1, "{line}");

        let mut said_no = screen();
        said_no.answer(Answer::No);
        let result = run(Mode::Background, &mut said_no, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{line}");
        assert_eq!(said_no.asked().len(), 1, "{line}");
        assert!(untouched(&said_no), "{line}");
    }
}

/// The person is asked, and then the element has lost its press action: a
/// yes to that line does nothing else in its place.
#[test]
fn an_element_that_lost_its_press_while_they_were_asked_is_not_pressed() {
    let next = tree_with("Send", |send| send.capabilities.press = false);
    let (error, received) =
        super::confirm_tests::run_as_the_screen_becomes(Mode::Background, next, "click #3");
    assert_eq!(error.unwrap().code, ErrorCode::NeedsDrive);
    assert!(received.is_empty());
}

/// Dry run and drive mode go on as they did: the one names the risk, the
/// other asks and then does the line.
#[test]
fn in_every_other_mode_the_same_lines_still_stop_for_the_person() {
    for line in NEVER {
        let mut fake = willing(fake());
        let result = run_pictured(Mode::DryRun, &mut fake, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{line}");

        // Real input goes through the gate also where auto mode chose it.
        for mode in [Mode::Auto, Mode::Drive] {
            let mut fake = fake_that_opens();
            fake.answer(Answer::No);
            let result = run_pictured(mode, &mut fake, line);
            let code = stop_code(&result);
            assert_eq!(code, Some(ErrorCode::NeedsConfirm), "{mode:?}: {line}");
            assert_eq!(fake.asked().len(), 1, "{mode:?}: {line}");
            assert!(untouched(&fake), "{mode:?}: {line}");
        }
    }
    let mut fake = fake_with(unpressed());
    fake.answer(Answer::No);
    let result = run(Mode::Auto, &mut fake, "click #3");
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    assert!(fake.asked().len() == 1 && untouched(&fake));
}

fn fake_that_opens() -> FakePlatform {
    let mut fake = fake();
    fake.set_installed(&["Notes"]);
    fake
}

/// With `drive.allow = "ask"` the person is asked for their mouse and
/// keyboard first, and then about the line: neither yes is the other.
#[test]
fn a_yes_to_real_input_is_not_a_yes_to_the_line() {
    let drive = Drive {
        allow: Allow::Ask,
        ..Drive::default()
    };
    let mut fake = fake();
    fake.answer(Answer::Yes);
    fake.answer(Answer::No);
    let mut session = session(Mode::Auto).with_person(&drive);
    let (number, _) = session.observe(&mut fake).unwrap();
    let lines = batch("click #3 double");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    assert!(fake.asked().len() == 2 && untouched(&fake));
}

/// There a double click, a drag, a click at a point and `open` run, so the
/// person is asked about each, and a yes does it.
#[test]
fn on_the_agents_own_desktop_they_are_asked_about_what_runs_there() {
    let own = || -> Session {
        let actions = Actions { scroll_amount: 3 };
        Session::new(
            super::fixtures::WINDOW,
            Mode::Background,
            rules(),
            Limits::default(),
            actions,
        )
        .with_pause(|_| {})
        .with_confirmation(&Safety::default())
        .on_desktop(Desktop::Own)
        .unwrap()
    };
    let run = |line: &str, answer| {
        let mut fake = fake();
        fake.set_shown(true);
        fake.answer(answer);
        let mut session = own();
        let (number, _) = session.observe(&mut fake).unwrap();
        session.pictured(super::point_fixtures::picture(1200, 600));
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        (result, fake)
    };
    for line in [
        "click #3",
        "click #3 double",
        "click #3 right",
        "click #3 ctrl",
        "drag #2 #3",
        "click 640,210",
        "open \"https://example.com/x\"",
    ] {
        let (result, fake) = run(line, Answer::Yes);
        assert_eq!(result.stopped, None, "{line}");
        assert_eq!(fake.asked().len(), 1, "{line}");
        assert!(!untouched(&fake), "{line}");

        let (result, fake) = run(line, Answer::No);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{line}");
        assert_eq!(fake.asked().len(), 1, "{line}");
        assert!(untouched(&fake), "{line}");
    }
    // What no session does there asks nobody, as before.
    for line in ["click #3 meta", "key alt+f"] {
        let (result, fake) = run(&format!("focus #4\n{line}"), Answer::Yes);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{line}");
        assert!(fake.asked().is_empty() && untouched(&fake), "{line}");
    }
    let press = Received::Action(handle(3), ElementAction::Press);
    assert_eq!(run("click #3", Answer::Yes).1.received(), [press]);
}
