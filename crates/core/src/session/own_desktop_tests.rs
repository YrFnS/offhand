//! Background mode on the agent's own desktop, and a session that has no
//! window yet.

use super::Session;
use super::fixtures::{SCROLL, WINDOW, batch, fake, handle, rules, stop_code, tree_with};
use super::point_fixtures::picture;
use crate::actions::Direction;
use crate::config::{Actions, Limits};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, OpenTarget};

const NAMED: &str = "background mode on the agent's own desktop cannot do this: ";

/// A session in `mode` that has no window, asked for `desktop`.
fn unbound(mode: Mode, desktop: Desktop) -> Session {
    let actions = Actions {
        scroll_amount: SCROLL,
    };
    Session::unbound(mode, rules(), Limits::default(), actions)
        .with_pause(|_| {})
        .on_desktop(desktop)
        .expect("the mode takes the desktop")
}

/// A background session on `desktop` that has the fixture window and has
/// observed it with a picture, and the snapshot's number.
fn observed(desktop: Desktop, fake: &mut FakePlatform) -> (Session, u64) {
    let mut session = unbound(Mode::Background, desktop);
    session.bind(WINDOW).expect("the session had no window");
    let (number, _) = session.observe(fake).expect("the fake has the window");
    session.pictured(picture(1200, 600));
    (session, number)
}

/// The fixture screen with "Save draft", #2, as a box that can be toggled,
/// expanded and selected.
fn boxed() -> FakePlatform {
    let mut fake = fake();
    let tree = tree_with("Save draft", |element| {
        element.capabilities.toggle = true;
        element.capabilities.expand = true;
        element.capabilities.select = true;
        element.state.checked = Some(false);
        element.state.expanded = Some(false);
    });
    super::fixtures::show(&mut fake, tree);
    fake
}

#[test]
fn open_starts_the_app_there_and_on_the_persons_desktop_needs_drive() {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Character Map"]);
    let line = batch(r#"open "Character Map""#);

    let mut own = unbound(Mode::Background, Desktop::Own);
    let result = own.run(&mut fake, 0, &line).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(fake.opened(), [OpenTarget::App("Character Map".to_owned())]);

    let mut fake = FakePlatform::new();
    fake.set_installed(&["Character Map"]);
    let mut person = unbound(Mode::Background, Desktop::Person);
    let stop = person.run(&mut fake, 0, &line).unwrap().stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::NeedsDrive);
    // As it was before there was a second desktop.
    assert_eq!(
        stop.error.message,
        "background mode cannot do this: what `open` opens comes to the front and takes the \
         keyboard"
    );
    assert!(fake.opened().is_empty());
}

/// What is not an app name cannot run there, so the line stops before the
/// gate: the person is not asked, and the platform is handed nothing.
#[test]
fn an_open_that_names_no_app_is_refused_there_before_anybody_is_asked() {
    for what in ["C:/Users", "C:/Users/me/notes.txt", "https://example.com/"] {
        let mut fake = FakePlatform::new();
        let mut session = unbound(Mode::Background, Desktop::Own)
            .with_confirmation(&crate::config::Safety::default());
        // A yes is waiting: no question may be answered by it.
        fake.answer(crate::platform::Answer::Yes);
        let line = batch(&format!("open \"{what}\""));
        let stop = session.run(&mut fake, 0, &line).unwrap().stopped;
        assert!(fake.asked().is_empty(), "{what}: the person was asked");
        assert!(fake.opened().is_empty(), "{what}");
        assert!(fake.received().is_empty(), "{what}");
        let stop = stop.unwrap_or_else(|| panic!("{what} was opened"));
        assert_eq!(stop.error.code, ErrorCode::Unsupported, "{what}");
        let said = &stop.error.message;
        assert!(
            said.contains("on the agent's own desktop"),
            "{what}: {said}"
        );
    }
}

#[test]
fn every_accessibility_action_but_focus_runs_there() {
    let action = |id, action| Received::Action(handle(id), action);
    let down = ElementAction::Scroll {
        direction: Direction::Down,
        amount: 2,
    };
    for (line, received) in [
        ("click #3", action(3, ElementAction::Press)),
        (
            "set #4 \"Sam\"",
            action(4, ElementAction::SetValue("Sam".to_owned())),
        ),
        ("scroll #6 down 2", action(6, down)),
        ("toggle #2", action(2, ElementAction::Toggle)),
        ("check #2", action(2, ElementAction::Toggle)),
        ("expand #2", action(2, ElementAction::Expand)),
        ("select #2", action(2, ElementAction::Select)),
    ] {
        let mut fake = boxed();
        // The person says yes to "Send", which the fixture's rules ask about.
        fake.answer(crate::platform::Answer::Yes);
        let (mut session, number) = observed(Desktop::Own, &mut fake);
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        // `check` reads the box back, and the fake's box does not change.
        if line != "check #2" {
            assert_eq!(result.stopped, None, "{line}");
        }
        let acts: Vec<_> = fake
            .received()
            .iter()
            .filter(|received| matches!(received, Received::Action(..)))
            .cloned()
            .collect();
        assert_eq!(acts, [received], "{line}");
    }
}

#[test]
fn what_it_cannot_perform_there_needs_drive_and_names_the_desktop() {
    for line in [
        "focus #4",
        "move #2",
        "move 10,10",
        "drag #2 #4",
        "key tab",
        r#"type "hi""#,
        // A point, and an element with no press action.
        "click 10,10",
        "click #7",
        "click #2 right",
        "scroll 10,10 down",
        "scroll down 2",
    ] {
        let mut fake = fake();
        let (mut session, number) = observed(Desktop::Own, &mut fake);
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        let stop = result.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::NeedsDrive, "{line}");
        assert!(stop.error.message.starts_with(NAMED), "{line}: {stop:?}");
        let acted =
            |received: &Received| matches!(received, Received::Action(..) | Received::Input(..));
        assert!(!fake.received().iter().any(acted), "{line}");
    }
}

#[test]
fn on_the_persons_desktop_focus_runs_and_no_message_names_another() {
    let mut fake = fake();
    let (mut session, number) = observed(Desktop::Person, &mut fake);
    let lines = batch("focus #4\nmove #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    let stop = result.stopped.expect("`move` needs drive");
    assert_eq!((result.done, stop.line), (1, 2));
    assert_eq!(
        stop.error.message,
        "background mode cannot do this: `move` moves the pointer"
    );
    let focus = Received::Action(handle(4), ElementAction::Focus);
    assert!(fake.received().contains(&focus));
}

#[test]
fn a_session_with_no_window_opens_and_waits_and_does_nothing_else() {
    let mut fake = fake();
    fake.set_installed(&["Character Map"]);
    let mut session = unbound(Mode::Background, Desktop::Own);
    assert!(!session.bound());
    let read = session.observe(&mut fake).map(|(number, _)| number);
    assert_eq!(read.unwrap_err().code, ErrorCode::StaleRef);

    // A line that names an element fails the batch whole, as before any
    // snapshot; one that needs the window stops at its line.
    let named = session.run(&mut fake, 0, &batch("click #2"));
    assert_eq!(named.unwrap_err().code, ErrorCode::StaleRef);
    let lines = batch("open \"Character Map\"\nwait 5\nkey tab\nwait 5");
    let result = session.run(&mut fake, 0, &lines).unwrap();
    assert_eq!((result.done, result.dropped), (2, 1));
    let stop = result.stopped.expect("`key` needs a window");
    assert_eq!(stop.error.code, ErrorCode::StaleRef);
    assert!(stop.error.message.contains("no window yet"), "{stop:?}");
    assert_eq!(fake.opened().len(), 1);

    // Given its window, it is a session as any other, once.
    session.bind(WINDOW).unwrap();
    assert!(session.bound());
    let (number, _) = session.observe(&mut fake).unwrap();
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(result.stopped, None);
    assert_eq!(session.bind(WINDOW).unwrap_err().code, ErrorCode::Refused);

    // The window taken back, its snapshot names nothing, and it can be
    // given a window again.
    session.unbind();
    assert!(!session.bound());
    let stale = session.run(&mut fake, number, &batch("click #2"));
    assert_eq!(stale.unwrap_err().code, ErrorCode::StaleRef);
    session.bind(WINDOW).unwrap();
    assert!(session.observe(&mut fake).is_ok());
}

#[test]
fn the_desktop_of_its_own_goes_with_background_mode_only() {
    let made = |mode, desktop| {
        let actions = Actions::default();
        Session::unbound(mode, rules(), Limits::default(), actions).on_desktop(desktop)
    };
    let on = |mode, desktop| made(mode, desktop).map(|session| session.desktop());
    assert_eq!(on(Mode::Background, Desktop::Own), Ok(Desktop::Own));
    // A dry run acts on nothing: the choice changes nothing.
    assert_eq!(on(Mode::DryRun, Desktop::Own), Ok(Desktop::Person));
    let refused = on(Mode::Drive, Desktop::Own).unwrap_err();
    assert_eq!(refused.code, ErrorCode::InvalidArgs);
    assert!(refused.message.contains("background mode only"));
    for mode in super::fixtures::MODES {
        assert_eq!(on(mode, Desktop::Person), Ok(Desktop::Person), "{mode:?}");
    }

    // And a dry run of `open` there opens nothing, as on the person's.
    let mut fake = FakePlatform::new();
    let mut session = made(Mode::DryRun, Desktop::Own).unwrap();
    let line = batch(r#"open "Character Map""#);
    let result = session.run(&mut fake, 0, &line).unwrap();
    assert_eq!((result.done, stop_code(&result)), (1, None));
    assert!(fake.opened().is_empty());
}
