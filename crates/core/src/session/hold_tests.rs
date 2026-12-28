//! `hold` and `release` lines: what they hold, what may run meanwhile, and
//! that nothing stays down, however the batch ends.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use super::fixtures::{MODES, batch, fake, fake_with, node, run, session, stop_code, tree_with};
use super::held_tests::Flaky;
use super::pause_tests::{grace, observed};
use super::stop_key_tests::{moments, quiet, watching};
use super::{BatchResult, Way};
use crate::actions::{Button, Key, NamedKey};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, InputEvent, InputKey, Modifier};

const SHIFT: InputKey = InputKey::Modifier(Modifier::Shift);
const CTRL: InputKey = InputKey::Modifier(Modifier::Ctrl);
const ALT: InputKey = InputKey::Modifier(Modifier::Alt);
const LEFT_DOWN: InputEvent = InputEvent::ButtonDown(Button::Left);
const LEFT_UP: InputEvent = InputEvent::ButtonUp(Button::Left);
/// The middle of `#2`, and of `#6`.
const DRAFT: InputEvent = InputEvent::PointerMove { x: 140, y: 210 };
const INBOX: InputEvent = InputEvent::PointerMove { x: -250, y: 350 };

const fn char(c: char) -> InputKey {
    InputKey::Key(Key::Char(c))
}

const fn down(key: InputKey) -> InputEvent {
    InputEvent::KeyDown(key)
}

const fn up(key: InputKey) -> InputEvent {
    InputEvent::KeyUp(key)
}

fn posted(fake: &FakePlatform) -> Vec<InputEvent> {
    let received = fake.received().iter().map(|received| match received {
        Received::Input(event) => event.clone(),
        Received::Action(..) => panic!("these tests post input only"),
    });
    received.collect()
}

/// Why the batch as a whole did not run.
fn refusal(lines: &str) -> String {
    let mut fake = fake();
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut fake).unwrap();
    let error = session.run(&mut fake, number, &batch(lines)).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidCommand, "{lines}");
    assert!(fake.received().is_empty(), "{lines}");
    error.message
}

fn why(ran: &BatchResult) -> (usize, ErrorCode, &str) {
    let stop = ran.stopped.as_ref().expect("the batch stopped");
    (stop.line, stop.error.code, &stop.error.message)
}

#[test]
fn a_key_stays_down_until_its_release_and_is_not_pressed_twice() {
    let mut fake = fake();
    let lines = "hold shift\nclick #2\nclick #2 shift+ctrl\nrelease shift\nclick #2";
    let ran = run(Mode::Drive, &mut fake, lines);
    assert_eq!((ran.done, ran.stopped), (5, None));
    let click = [DRAFT, LEFT_DOWN, LEFT_UP];
    let with_ctrl = [DRAFT, down(CTRL), LEFT_DOWN, LEFT_UP, up(CTRL)];
    let expected = [&[down(SHIFT)][..], &click, &with_ctrl, &[up(SHIFT)], &click];
    assert_eq!(posted(&fake), expected.concat());
}

#[test]
fn a_button_is_held_from_one_element_to_another() {
    let mut fake = fake();
    let lines = "hold mouse #2\nmove #6\nwait 100\nrelease mouse";
    let ran = run(Mode::Drive, &mut fake, lines);
    assert_eq!((ran.done, ran.stopped), (4, None));
    assert_eq!(posted(&fake), [DRAFT, LEFT_DOWN, INBOX, LEFT_UP]);

    let mut fake = self::fake();
    run(Mode::Drive, &mut fake, "hold mouse \"Save draft\" right");
    let right = [
        InputEvent::ButtonDown(Button::Right),
        InputEvent::ButtonUp(Button::Right),
    ];
    assert_eq!(posted(&fake)[1..], right);
}

#[test]
fn whatever_is_down_at_the_end_of_a_batch_is_let_go_newest_first() {
    let all = [down(CTRL), down(SHIFT), down(char('w'))];
    let let_go = [up(char('w')), up(SHIFT), up(CTRL)];
    for (lines, stops) in [
        ("hold ctrl+shift\nhold w", None),
        (
            "hold ctrl+shift\nhold w\nmove #99",
            Some(ErrorCode::InvalidCommand),
        ),
        ("hold ctrl+shift\nhold w\nrelease", None),
    ] {
        let mut fake = fake();
        let ran = run(Mode::Drive, &mut fake, lines);
        assert_eq!(stop_code(&ran), stops, "{lines}");
        assert_eq!(
            posted(&fake),
            [all.clone(), let_go.clone()].concat(),
            "{lines}"
        );
    }
}

#[test]
fn an_error_and_a_panic_let_go_of_it_too() {
    // shift down, then the first event of the click goes wrong.
    for panics in [false, true] {
        let mut flaky = Flaky::after(1);
        flaky.panics = panics;
        let ran = catch_unwind(AssertUnwindSafe(|| {
            run(Mode::Drive, &mut flaky, "hold shift\nclick #2")
        }));
        assert_eq!(ran.is_err(), panics);
        assert_eq!(flaky.posted(), [down(SHIFT), up(SHIFT)]);
    }
    // A release that fails is tried again, and a line says that it failed.
    let mut flaky = Flaky::after(1);
    let ran = run(Mode::Drive, &mut flaky, "hold shift\nrelease shift");
    assert_eq!(stop_code(&ran), Some(ErrorCode::Io));
    assert_eq!(flaky.posted(), [down(SHIFT), up(SHIFT)]);
    // Twice, too.
    let mut flaky = Flaky::after(1);
    flaky.faults = 2;
    run(Mode::Drive, &mut flaky, "hold shift\nrelease shift");
    assert_eq!(flaky.posted(), [down(SHIFT), up(SHIFT)]);
    // A press that fails may have gone out all the same.
    let mut flaky = Flaky::after(1);
    run(Mode::Drive, &mut flaky, "hold ctrl+shift");
    assert_eq!(flaky.posted(), [down(CTRL), up(SHIFT), up(CTRL)]);
}

#[test]
fn the_stop_key_and_the_persons_input_let_go_of_it() {
    // While the `wait` runs, which is where a hold lasts.
    let lines = "hold w\nwait 5000\nclick #2";
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Drive, &mut fake);
    quiet(&mut fake, 3 + 2 + 4);
    fake.press(&moments([0, 300]));
    let ran = session.run(&mut fake, number, &batch(lines)).unwrap();
    assert!(session.stopped());
    assert_eq!(why(&ran).0, 2);
    assert_eq!(posted(&fake), [down(char('w')), up(char('w'))]);

    let mut fake = self::fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    fake.person().acts_after(3 + 4, Duration::ZERO);
    let ran = session.run(&mut fake, number, &batch(lines)).unwrap();
    assert!(session.paused());
    assert_eq!(why(&ran).0, 2);
    assert_eq!(posted(&fake), [down(char('w')), up(char('w'))]);
}

#[test]
fn a_window_that_comes_in_front_does_not_get_the_key() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    let mut behind = super::fixtures::window();
    behind.focused = false;
    let second = Duration::from_secs(1);
    fake.set_window_after(second, behind, super::fixtures::tree());
    let ran = session.run(&mut fake, number, &batch("hold w\nwait 5000"));
    let ran = ran.unwrap();
    assert_eq!((why(&ran).0, why(&ran).1), (2, ErrorCode::Refused));
    assert_eq!(posted(&fake), [down(char('w')), up(char('w'))]);
    assert!(fake.slept() < Duration::from_secs(5), "it did not wait on");
}

#[test]
fn the_gate_judges_what_a_line_means_with_the_key_that_is_down() {
    // `alt+f4` is a risk shortcut here, and nobody is asked while Alt is down.
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let ran = run(Mode::Drive, &mut fake, "hold alt\nkey f4");
    let (line, code, message) = why(&ran);
    assert_eq!((line, code), (2, ErrorCode::Refused));
    assert!(message.contains("`alt+f4` is a risk shortcut"), "{message}");
    assert!(message.contains("nobody is asked while"), "{message}");
    assert!(fake.asked().is_empty());
    assert_eq!(posted(&fake), [down(ALT), up(ALT)]);
    // Held itself, it is the shortcut as well.
    let mut fake = self::fake();
    let ran = run(Mode::Drive, &mut fake, "hold alt\nhold f4");
    assert_eq!((why(&ran).0, why(&ran).1), (2, ErrorCode::Refused));
    // In a dry run the person's yes is what it needs.
    let ran = run(Mode::DryRun, &mut self::fake(), "hold alt\nkey f4");
    assert_eq!((why(&ran).0, why(&ran).1), (2, ErrorCode::NeedsConfirm));
}

#[test]
fn a_button_held_on_a_risky_element_and_one_dropped_there_are_presses() {
    // Asked before the button goes down, as for a click.
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let ran = run(Mode::Drive, &mut fake, "hold mouse #3\nrelease mouse");
    assert_eq!((ran.done, fake.asked().len()), (2, 1));
    let mut fake = self::fake();
    let ran = run(Mode::Drive, &mut fake, "hold mouse #3");
    assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm));
    assert!(posted(&fake).is_empty());
    // And refused where the button would go up.
    let mut fake = self::fake();
    let ran = run(Mode::Drive, &mut fake, "hold mouse #2\nmove \"Send\"");
    let (line, code, message) = why(&ran);
    assert_eq!((line, code), (2, ErrorCode::Refused));
    assert!(message.contains("risk word `send`"), "{message}");
    assert_eq!(posted(&fake), [DRAFT, LEFT_DOWN, LEFT_UP]);
    // With only a key down a move presses nothing.
    let mut fake = self::fake();
    let ran = run(Mode::Drive, &mut fake, "hold shift\nmove \"Send\"");
    assert_eq!(ran.stopped, None);
}

#[test]
fn a_key_that_types_is_held_to_the_field_it_goes_to() {
    let mut fake = fake_with(super::fixtures::tree_focused_on("Password"));
    let ran = run(Mode::Drive, &mut fake, "hold w");
    assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm));
    let asked = &fake.asked()[0].0;
    assert!(asked.contains("types into a password field"), "{asked}");
    assert!(!asked.contains("hold w"), "the key is not shown: {asked}");
    // Space on a button would press it again and again.
    let mut fake = fake_with(super::fixtures::tree_focused_on("Save draft"));
    let ran = run(Mode::Drive, &mut fake, "hold space");
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    // On a canvas it is what drags the sheet.
    let sheet = tree_with("3 unread", |text| {
        *text = node(7, Role::Document, "Sheet", Some((0, 0, 100, 100)));
    });
    let mut fake = fake_with(sheet);
    let ran = run(Mode::Drive, &mut fake, "hold space\ndrag #2 #6");
    assert_eq!(ran.stopped, None);
    let space = InputKey::Key(Key::Named(NamedKey::Space));
    let short = |by| InputEvent::PointerMove {
        x: -250 + by,
        y: 350 - by,
    };
    let drag = [DRAFT, LEFT_DOWN, short(2), short(1), INBOX, LEFT_UP];
    let expected = [&[down(space)][..], &drag, &[up(space)]].concat();
    assert_eq!(posted(&fake), expected);
}

#[test]
fn a_batch_that_cannot_hold_so_does_nothing_at_all() {
    for (lines, says) in [
        (
            "hold shift\ntype \"a\"",
            "line 2: `type \"a\"` cannot run while a key is held",
        ),
        ("hold w\nopen \"Mail\"", "cannot run while a key is held"),
        (
            "hold w\nconfirm \"Go on?\"",
            "cannot run while a key is held",
        ),
        ("hold w\nwait \"Ready\"", "`wait` with a time can"),
        ("hold mouse #2\nclick #2", "while a mouse button is held"),
        (
            "hold mouse #2\nhold mouse #6",
            "a mouse button is held down already",
        ),
        (
            "hold shift\nhold ctrl+shift",
            "`shift` is held down already",
        ),
        ("hold w\nkey w", "`w` is held down already"),
        ("hold enter", "again and again"),
        (
            "click #2\nrelease shift",
            "line 2: `release shift` finds nothing",
        ),
        ("release", "finds nothing to let go of"),
    ] {
        let message = refusal(lines);
        assert!(message.contains(says), "{lines}: {message}");
    }
    // The person could not stop a session that holds the key they stop it with.
    let mut fake = fake();
    let ran = run(Mode::Drive, &mut fake, "hold esc");
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    assert!(posted(&fake).is_empty());
}

#[test]
fn only_real_input_holds() {
    for mode in MODES {
        let mut fake = fake();
        let ran = run(mode, &mut fake, "hold w\nclick #2");
        let code = match mode {
            Mode::DryRun | Mode::Guide | Mode::Auto | Mode::Drive => None,
            Mode::Background => Some(ErrorCode::NeedsDrive),
        };
        assert_eq!(stop_code(&ran), code, "{mode:?}");
        if mode == Mode::Auto {
            // The press action of `#2` would go round the key.
            assert_eq!(ran.ways, [(1, Way::Real), (2, Way::Real)]);
            assert!(posted(&fake).contains(&LEFT_DOWN));
        } else if mode != Mode::Drive {
            assert!(fake.received().is_empty());
        }
    }
    let mut fake = fake();
    let mut own = session(Mode::Background).on_desktop(Desktop::Own).unwrap();
    let (number, _) = own.observe(&mut fake).unwrap();
    let ran = own.run(&mut fake, number, &batch("hold shift")).unwrap();
    assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsDrive));
}

#[test]
fn a_stop_before_the_hold_presses_nothing() {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Drive, &mut fake);
    let now = Instant::now();
    fake.press(&[now, now]);
    let ran = session
        .run(&mut fake, number, &batch("hold shift"))
        .unwrap();
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    assert!(posted(&fake).is_empty());
}
