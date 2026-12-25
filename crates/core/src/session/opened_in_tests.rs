//! Two agents and one window: the dialog of a hidden one, and an address
//! that `open` brings into a window another agent works.

use std::time::Duration;

use super::Session;
use super::fixtures::{WINDOW, batch, fake, tree, window};
use crate::agents::Seat;
use crate::agents::fixtures::Folder;
use crate::config::{Actions, Limits};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{MadeBy, OpenTarget, Window, WindowHandle};
use crate::safety::RiskRules;

const PAGE: &str = "https://example.com/a";
const NEW: WindowHandle = WindowHandle(8);
const SECOND: Duration = Duration::from_secs(1);

fn drive(seat: Seat, on: WindowHandle, fake: &FakePlatform) -> Session {
    let rules = RiskRules::new(&[], &[], &["https".to_owned()]).unwrap();
    let (limits, actions) = (Limits::default(), Actions::default());
    Session::new(on, Mode::Drive, rules, limits, actions)
        .with_seat(Some(seat))
        .with_pause(fake.sleeper())
}

/// The browser's window as the fixture has it, behind and with this title.
fn browser(title: &str, focused: bool) -> Window {
    Window {
        title: title.to_owned(),
        focused,
        ..window()
    }
}

fn works(seat: &Seat) {
    let mut nobody = |_| MadeBy::Unknown;
    let claimed = seat.claim(None, WINDOW, &mut |_| Ok(Vec::new()), &mut nobody);
    claimed.unwrap();
}

/// Opens the page while another agent works the browser's window, or not, and
/// the page brings `after` a second. Gives the error and the time it took.
fn opens(worked: bool, after: Window) -> (Option<Error>, Duration) {
    let folder = Folder::new(&format!(
        "lands-{worked}-{}-{}-{}",
        after.handle.0, after.focused, after.title
    ));
    let mut fake = FakePlatform::new();
    fake.set_window(browser("Mail", false), tree());
    fake.brings(PAGE, SECOND, after, tree());
    let other = folder.agent("claude");
    if worked {
        works(&other);
    }
    let mut session = drive(folder.agent("b"), NEW, &fake);
    let line = batch(&format!("open \"{PAGE}\""));
    let ran = session.run(&mut fake, 0, &line).unwrap();
    assert_eq!(fake.opened(), [OpenTarget::Address(PAGE.to_owned())]);
    (ran.stopped.map(|stop| stop.error), fake.slept())
}

#[test]
fn a_page_that_opens_in_a_window_another_agent_works_is_said() {
    // It comes to the front, with the page or before it has it.
    for title in ["Example", "Mail"] {
        let (error, _) = opens(true, browser(title, true));
        let error = error.expect("the line says so");
        assert_eq!(error.code, ErrorCode::Refused);
        let said = format!(
            "the address was opened, and by what the windows show it went into the window 7 \
             \"Mail\" \"{title}\", which agent 1 (claude) works"
        );
        assert!(error.message.starts_with(&said), "{error}");
    }
    // It has the page and stays behind.
    let (error, _) = opens(true, browser("Example", false));
    assert!(error.expect("the line says so").message.contains("agent 1"));
}

#[test]
fn a_page_in_a_window_of_its_own_is_no_other_agents() {
    let own = Window {
        handle: NEW,
        ..browser("Example", true)
    };
    let (error, took) = opens(true, own);
    assert_eq!(error, None);
    assert!(took < SECOND * 3 / 2, "it waits no longer: {took:?}");
    // One that shows nothing in time is said nothing of.
    assert_eq!(opens(true, browser("Mail", false)).0, None);
}

#[test]
fn an_agent_that_is_alone_waits_for_no_window() {
    let opened = opens(false, browser("Example", true));
    assert_eq!(opened, (None, Duration::ZERO));
}

#[test]
fn the_dialog_of_a_hidden_window_goes_with_that_window() {
    let folder = Folder::new("hidden-owner");
    let dialog = Window {
        handle: NEW,
        title: "Save as".to_owned(),
        ..window()
    };
    let mut fake = fake();
    fake.set_owned(WINDOW, dialog, tree());
    let other = folder.agent("a");
    works(&other);
    // Its app hides the window, and the dialog is listed as one of its own.
    fake.hide(WINDOW);
    let mut session = drive(folder.agent("b"), NEW, &fake);
    let number = session.observe(&mut fake).unwrap().0;
    let refused = session.run(&mut fake, number, &batch("click #2"));
    let said = "the window 8 goes with the window 7, which is being worked by agent 1 (a)";
    let refused = refused.unwrap_err();
    assert!(refused.message.starts_with(said), "{refused}");
    assert!(session.kept_off() && fake.received().is_empty());
    drop(other);
    let ran = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(ran.done, 1, "{ran:?}");
}
