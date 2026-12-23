//! One session that takes a text from one window to another and back, on a
//! desktop of offhand's own. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_several -- --ignored --exact
//! --nocapture one_session_copies_a_text_from_one_app_to_another_and_back`.
//!
//! The test makes a desktop and has a background session open two Character
//! Maps on it, as an agent would, each with a line of `act`. No text is
//! typed: `set` changes the field of the one the session is at, so nothing is
//! posted and there is no watch window. Nothing comes onto the person's
//! screen: a thread on their desktop reads their window in front and the
//! window that has their keyboard every few milliseconds from before the
//! desktop is made until after it is gone, and both must stay what they
//! were, so a person who changes windows while the test runs fails it. It
//! ends by holding that both apps ended and its desktop is gone. The element
//! name is the English one.
//!
//! It fails at its start, with nothing started, when a Character Map is
//! running already: `open` starts none beside one of the person's.

#![cfg(windows)]

mod own_desk;
mod own_input_person;

use std::time::Duration;

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::Role;
use offhand_core::platform::{Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_desk::{desktops, find, in_front, runs, same_front, wait_for};
use own_input_person::watch;

/// The text field of Character Map.
const FIELD: &str = "Characters to copy :";

struct Desk {
    platform: WindowsPlatform,
    session: Session,
}

impl Desk {
    /// Opens a Character Map with lines of the session, which has its window
    /// from then on.
    fn open(&mut self) -> Window {
        let lines = "open \"Character Map\"\nwait \"Characters to copy\"";
        let batch = parse_batch(lines, 10).expect("the lines parse");
        let number = self.session.number();
        let mut only = |_: &dyn Platform, windows: Vec<Window>| {
            assert_eq!(windows.len(), 1, "one window came: {windows:?}");
            Ok(windows[0].clone())
        };
        let ran = (self.session).run_opening(&mut self.platform, number, &batch, &mut only);
        assert_eq!(ran.expect("the batch runs").stopped, None);
        let now = self.session.current().expect("the session has the window");
        println!("RAN: opened window {}", now.handle.0);
        now.clone()
    }

    /// Reads `window` as `observe` does that names it, and gives the number
    /// of the snapshot, the number of its field and the text in that.
    fn look(&mut self, window: &Window) -> (u64, u32, String) {
        if self.session.current().map(|now| now.handle) != Some(window.handle) {
            let turned = self.session.turn_to(window, false);
            turned.expect("the session goes to the window");
        }
        let read = self.session.observe(&mut self.platform);
        let (number, snapshot) = read.expect("the window is read");
        let is_field = |role, name: &str| role == Role::TextField && name == FIELD;
        let mut elements = snapshot.elements().iter();
        let field = elements.find(|element| is_field(element.role, &element.name));
        let field = field.expect("the field is listed");
        let text = field.value.clone().unwrap_or_default();
        (number, field.id, text.trim_end().to_owned())
    }

    fn set(&mut self, number: u64, field: u32, text: &str) -> Result<(), ErrorCode> {
        let line = format!("set #{field} \"{text}\"");
        let batch = parse_batch(&line, 10).expect("the line parses");
        let ran = self.session.run(&mut self.platform, number, &batch);
        let stopped = ran.map_err(|error| error.code)?.stopped;
        stopped.map_or(Ok(()), |stop| Err(stop.error.code))
    }

    /// What the field of `window` holds, by the platform and not by the
    /// session, which has to look again after that.
    fn holds(&mut self, window: &Window) -> String {
        let read = self.platform.snapshot(window.handle);
        let field = find(&read.expect("the window is read"), Role::TextField, FIELD);
        field.value.unwrap_or_default().trim_end().to_owned()
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts two Character Maps on it"]
fn one_session_copies_a_text_from_one_app_to_another_and_back() {
    let (front, watched) = (in_front(), watch());
    let platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let name = platform.own_desktop().expect("it has a desktop").to_owned();
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let limits = Limits::default();
    let session = Session::unbound(Mode::Background, rules, limits, Actions::default())
        .with_windows()
        .on_desktop(Desktop::Own)
        .expect("background mode takes the desktop");
    let mut desk = Desk { platform, session };

    let one = desk.open();
    let other = desk.open();
    assert_ne!(one.handle, other.handle);
    let has: Vec<_> = (desk.session.windows().iter())
        .map(|window| window.handle)
        .collect();
    assert_eq!(has, [other.handle, one.handle], "both, the later one first");

    let (at_one, field, _) = desk.look(&one);
    assert_eq!(desk.set(at_one, field, "Apples é ع"), Ok(()));
    let (at_one, field, value) = desk.look(&one);
    assert_eq!(value, "Apples é ع");

    // At the other window, a line for the first one's snapshot does nothing.
    assert_eq!(desk.look(&other).2, "");
    let stale = desk.set(at_one, field, "Row 12");
    assert_eq!(stale, Err(ErrorCode::StaleRef));
    assert_eq!(desk.holds(&one), "Apples é ع");
    assert_eq!(desk.holds(&other), "");
    let (at_other, field, _) = desk.look(&other);
    assert_eq!(desk.set(at_other, field, &value), Ok(()));
    assert_eq!(desk.holds(&other), "Apples é ع");
    println!("RAN: the text of the first window is in the other one");

    // And back, with the text as the other window has it then.
    let (at_other, field, _) = desk.look(&other);
    let more = format!("{value} and pears");
    assert_eq!(desk.set(at_other, field, &more), Ok(()));
    let (_, _, value) = desk.look(&other);
    assert_eq!(desk.holds(&one), "Apples é ع", "only the other changed");
    let (at_one, field, _) = desk.look(&one);
    assert_eq!(desk.set(at_one, field, &value), Ok(()));
    assert_eq!(desk.holds(&one), "Apples é ع and pears");
    println!("RAN: and the text of the other window is back in the first one");

    let apps = desk.platform.apps().expect("the desktop's apps are listed");
    let pids: Vec<_> = apps.iter().map(|app| app.pid).collect();
    assert_eq!(pids.len(), 2, "{apps:?}");
    drop(desk);
    let ended = wait_for(|| (!pids.iter().any(|pid| runs(*pid))).then_some(()));
    assert!(ended.is_some(), "one of {pids:?} outlived the platform");
    let gone = wait_for(|| (!desktops().contains(&name)).then_some(()));
    assert!(gone.is_some(), "{name} is still in {:?}", desktops());
    let looks = watched.same_throughout();
    same_front(front);
    println!("RAN: the person's front window and keyboard were the same in {looks} looks");
}
