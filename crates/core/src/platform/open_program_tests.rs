//! A program's file name on an `open` line, as a session judges it before
//! a platform looks for an app: on Windows that name also finds the Start
//! menu entry whose program it is (`open "charmap"`), and it does so on
//! what these tests hold: the gate judges the text as it judges an app's
//! name, on both desktops, and a platform is handed nothing else.
//! The fake platform's installed names stand for what a platform finds.

use crate::actions::parse_batch;
use crate::config::{Actions, Limits, Safety};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, OpenTarget};
use crate::safety::RiskRules;
use crate::session::{BatchResult, Session};

/// Runs `open "what"` in a session with no window, in `mode` on `desktop`,
/// on a machine where `charmap` and `charmap.exe` are there to open.
fn open(mode: Mode, desktop: Desktop, fake: &mut FakePlatform, what: &str) -> BatchResult {
    fake.set_installed(&["Character Map", "charmap", "charmap.exe"]);
    let rules = RiskRules::new(&["delete".to_owned()], &[], &["https".to_owned()]).unwrap();
    let actions = Actions { scroll_amount: 4 };
    let mut session = Session::unbound(mode, rules, Limits::default(), actions)
        .with_confirmation(&Safety::default())
        .on_desktop(desktop)
        .expect("the mode takes the desktop");
    let line = parse_batch(&format!("open \"{what}\""), 10).unwrap();
    session.run(fake, 0, &line).unwrap()
}

const PLACES: [(Mode, Desktop); 2] = [
    (Mode::Background, Desktop::Own),
    (Mode::Drive, Desktop::Person),
];

#[test]
fn a_programs_name_passes_the_gate_as_an_apps_name_does() {
    for (mode, desktop) in PLACES {
        for (what, found) in [
            ("Character Map", "Character Map"),
            ("charmap", "charmap"),
            ("CharMap", "charmap"),
            (" charmap ", "charmap"),
        ] {
            let mut fake = FakePlatform::new();
            let result = open(mode, desktop, &mut fake, what);
            assert_eq!((result.done, result.stopped), (1, None), "{what}");
            assert!(fake.asked().is_empty(), "{what}: the person was asked");
            assert_eq!(fake.opened(), [OpenTarget::App(found.to_owned())], "{what}");
        }
    }
}

/// The names the gate opens unasked are the ones `plain_name` is true of,
/// which is what a platform asks before it reaches an app another way.
#[test]
fn a_plain_name_is_the_name_the_gate_opens_unasked() {
    let rules = RiskRules::new(&[], &[], &["https".to_owned()]).unwrap();
    for what in [
        "Character Map",
        "charmap",
        "Node.js",
        "Python 3.15",
        "a~b",
        "100%",
        "$app",
        "https://example.com/",
        "C:/Users",
    ] {
        let target = OpenTarget::of(what).unwrap();
        let app = matches!(target, OpenTarget::App(_));
        assert_eq!(
            target.plain_name(),
            app && rules.opens_freely(what),
            "{what}"
        );
    }
    assert!(OpenTarget::of("charmap").unwrap().plain_name());
    assert!(!OpenTarget::of("Node.js").unwrap().plain_name());
}

/// A path, a drive and a stream of a file are never an app's name, so no
/// platform looks for a program of that name. On the agent's own desktop
/// they stop before the gate.
#[test]
fn text_that_is_no_name_is_refused_on_the_agents_desktop_and_asks_nobody() {
    for what in [
        "C:/Windows/System32/charmap.exe",
        "System32/charmap",
        "../charmap",
        "C:charmap",
        "charmap:stream",
        "charmap.exe:stream",
        "charmap.exe::$DATA",
    ] {
        let mut fake = FakePlatform::new();
        // A yes is waiting: no question may be answered by it.
        fake.answer(Answer::Yes);
        let result = open(Mode::Background, Desktop::Own, &mut fake, what);
        let stop = result
            .stopped
            .unwrap_or_else(|| panic!("{what} was opened"));
        assert_eq!(stop.error.code, ErrorCode::Unsupported, "{what}");
        assert!(fake.asked().is_empty(), "{what}: the person was asked");
        assert!(fake.opened().is_empty(), "{what}");
    }
}

/// Text with something after the name, and a device's name, pass the gate
/// as a name does and name nothing a platform has: nobody is asked.
#[test]
fn a_name_with_more_after_it_opens_nothing_and_asks_nobody() {
    for (mode, desktop) in PLACES {
        for what in ["charmap -a", "charmap charmap", "con", "nul"] {
            let mut fake = FakePlatform::new();
            fake.answer(Answer::Yes);
            let result = open(mode, desktop, &mut fake, what);
            let stop = result
                .stopped
                .unwrap_or_else(|| panic!("{what} was opened"));
            assert_eq!(stop.error.code, ErrorCode::InvalidCommand, "{what}");
            assert!(fake.asked().is_empty(), "{what}: the person was asked");
            assert!(fake.opened().is_empty(), "{what}");
        }
    }
}

/// A dot is in the names of apps (`Node.js`), so core cannot refuse text
/// that has one: the gate asks about it, as it did, whatever follows the
/// dot, and only a yes lets a platform look for it.
#[test]
fn a_name_with_a_dot_is_asked_about_as_it_was() {
    for (mode, desktop) in PLACES {
        for what in ["charmap.exe", "charmap.cmd", "charmap.", "charmap.exe.lnk"] {
            // Nobody answers.
            let mut fake = FakePlatform::new();
            let result = open(mode, desktop, &mut fake, what);
            let stop = result
                .stopped
                .unwrap_or_else(|| panic!("{what} was opened"));
            assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{what}");
            assert_eq!(fake.asked().len(), 1, "{what}");
            assert!(fake.opened().is_empty(), "{what}");
        }
        // Their yes hands the platform the text as it was written.
        let mut fake = FakePlatform::new();
        fake.answer(Answer::Yes);
        let result = open(mode, desktop, &mut fake, "charmap.exe");
        assert_eq!(result.stopped, None);
        assert_eq!(fake.opened(), [OpenTarget::App("charmap.exe".to_owned())]);
    }
}
