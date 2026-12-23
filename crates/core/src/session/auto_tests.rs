//! Auto mode runs a line as background mode does where that can do it, and
//! as drive mode does where it cannot: one way, chosen before anything is
//! done, and never past the setting, the person or the safety gate.

use std::time::Duration;

use super::fixtures::{
    batch, fail_after_the_stop_key, fake, fake_with, handle, rules, session, stop_code, tree,
    tree_focused_on, tree_with, window,
};
use super::front_tests::BEHIND;
use super::opening_tests::only;
use super::{BatchResult, RealInput, Session, Way, window_tests};
use crate::config::{Actions, Allow, Drive, Limits};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Capabilities, Role};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction};

/// Lines that background mode answers `needs_drive` on the person's desktop.
/// None is stopped by the gate or by where it points.
const BEYOND: [&str; 17] = [
    "type \"hi\"",
    "key tab",
    "key ctrl+a",
    "move #2",
    "drag #2 #4",
    "click #2 right",
    "click #2 middle",
    "click #2 double",
    "click #2 ctrl",
    "click #7",
    "scroll down 2",
    "scroll #2 down",
    "window front",
    "window move 10,20",
    "window minimize",
    "window restore",
    "open \"Notes\"",
];

/// Lines that background mode runs.
const WITHIN: [&str; 8] = [
    "click #2",
    "click button \"Save draft\"",
    "scroll #6 down",
    "set #4 \"Sam\"",
    "focus #4",
    "wait 5",
    "wait \"Inbox\"",
    "wait \"Nowhere\" gone",
];

pub(super) fn allow(allow: Allow) -> Drive {
    Drive {
        allow,
        ..Drive::default()
    }
}

/// Observes in a new session of `mode` under `drive`, then runs `lines`.
fn run(mode: Mode, drive: &Drive, fake: &mut FakePlatform, lines: &str) -> (BatchResult, Session) {
    let mut session = session(mode).with_person(drive);
    let (number, _) = session.observe(fake).unwrap();
    let result = session.run(fake, number, &batch(lines)).unwrap();
    (result, session)
}

/// The fixture window in front, on two displays, with an app called Notes
/// that `open` finds.
fn desk() -> FakePlatform {
    let mut fake = window_tests::desk(true);
    fake.set_installed(&["Notes"]);
    fake
}

fn message(result: &BatchResult) -> &str {
    &result.stopped.as_ref().expect("it stopped").error.message
}

fn posted_input(fake: &FakePlatform) -> bool {
    let input = |received: &Received| matches!(received, Received::Input(_));
    fake.received().iter().any(input)
}

#[test]
fn a_line_goes_beyond_background_exactly_where_background_answers_needs_drive() {
    for line in BEYOND {
        let (background, _) = run(Mode::Background, &allow(Allow::Never), &mut desk(), line);
        assert_eq!(
            stop_code(&background),
            Some(ErrorCode::NeedsDrive),
            "{line}"
        );
        // The same reason, and then whose no it is.
        let mut fake = desk();
        let (never, _) = run(Mode::Auto, &allow(Allow::Never), &mut fake, line);
        assert_eq!(stop_code(&never), Some(ErrorCode::NeedsDrive), "{line}");
        let said = message(&never).strip_prefix(message(&background));
        assert_eq!(
            said,
            Some(
                ". Real input would do it, and the person's setting drive.allow = \"never\" keeps \
                 it off. Tell the person, and do not try to reach the same end another way."
            ),
            "{line}: {}",
            message(&never)
        );
        assert!(
            fake.received().is_empty() && fake.opened().is_empty(),
            "{line}"
        );
        assert!(fake.window_changes().is_empty() && fake.asked().is_empty());
    }
    for line in WITHIN {
        for setting in [Allow::Always, Allow::Ask, Allow::Never] {
            let (mut fake, mut other) = (desk(), desk());
            let (auto, _) = run(Mode::Auto, &allow(setting), &mut fake, line);
            let (background, _) = run(Mode::Background, &allow(setting), &mut other, line);
            assert_eq!(auto.stopped, None, "{line}");
            assert_eq!(auto.screen, background.screen, "{line}");
            assert_eq!(fake.received(), other.received(), "{line}");
            assert!(!posted_input(&fake) && fake.asked().is_empty(), "{line}");
        }
    }
}

#[test]
fn beyond_background_a_line_does_what_it_does_in_drive_mode() {
    for line in BEYOND {
        let (mut fake, mut other) = (desk(), desk());
        let (auto, _) = run(Mode::Auto, &Drive::default(), &mut fake, line);
        let (drive, _) = run(Mode::Drive, &Drive::default(), &mut other, line);
        assert_eq!(auto.stopped, drive.stopped, "{line}");
        assert_eq!(fake.received(), other.received(), "{line}");
        assert_eq!(fake.window_changes(), other.window_changes(), "{line}");
        assert_eq!(fake.opened(), other.opened(), "{line}");
        assert_eq!(fake.asked(), other.asked(), "{line}");
    }
    // A list that only a click opens is the one line where the two say it
    // in other words; both leave it to real input.
    let list = tree_with("To", |list| {
        list.role = Role::ComboBox;
        list.capabilities = Capabilities::default();
    });
    let line = "set #4 \"Sam\"";
    let needs = Some(ErrorCode::NeedsDrive);
    for (mode, setting) in [
        (Mode::Background, Allow::Always),
        (Mode::Auto, Allow::Never),
    ] {
        let mut fake = fake_with(list.clone());
        let (result, _) = run(mode, &allow(setting), &mut fake, line);
        assert_eq!(stop_code(&result), needs, "{mode:?}");
        assert!(fake.received().is_empty(), "{mode:?}");
    }
    let mut fake = fake_with(list);
    run(Mode::Auto, &Drive::default(), &mut fake, line);
    assert!(posted_input(&fake), "it clicks the list open");
}

#[test]
fn a_result_says_the_way_of_each_line_that_acted() {
    let lines = "click #2\nwait 5\nclick #2 right\nwindow move 10,20\nset #4 \"Sam\"";
    let (result, _) = run(Mode::Auto, &Drive::default(), &mut desk(), lines);
    assert_eq!(result.stopped, None);
    let ways = [
        (1, Way::Behind),
        (3, Way::Real),
        (4, Way::Screen),
        (5, Way::Behind),
    ];
    assert_eq!(result.ways, ways, "a wait acts on nothing");
    // A line that was stopped did nothing, so it has none.
    let (result, _) = run(
        Mode::Auto,
        &Drive::default(),
        &mut desk(),
        "click #2\nclick #3",
    );
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    assert_eq!(result.ways, [(1, Way::Behind)]);
    // Nor has one refused before its first event, after one that posted.
    let mut fake = desk();
    let (_, mut session) = run(Mode::Auto, &Drive::default(), &mut fake, "click #2 right");
    let mut behind = window();
    behind.focused = false;
    fake.set_window(behind, tree());
    let result = session.run(&mut fake, 1, &batch("type \"hi\"")).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(result.ways.is_empty(), "{:?}", result.ways);
    // Every other mode has one way for all of its lines, and says none.
    for mode in [Mode::DryRun, Mode::Background, Mode::Drive] {
        let (result, session) = run(mode, &Drive::default(), &mut desk(), "click #2");
        assert_eq!(
            (result.stopped, result.ways),
            (None, Vec::new()),
            "{mode:?}"
        );
        assert_eq!(session.real_input(), None, "{mode:?}");
    }
}

/// An event whose post failed can have reached the app all the same.
#[test]
fn a_line_whose_first_event_failed_is_named_as_begun() {
    let begun_with_nothing_received = |calls| {
        let mut fake = desk();
        let (_, mut session) = run(Mode::Auto, &Drive::default(), &mut fake, "wait 5");
        fake.fail_after(calls, Error::new(ErrorCode::Io, "it failed"));
        let result = session.run(&mut fake, 1, &batch("click #2 right"));
        let ways = result.map(|result| result.ways).unwrap_or_default();
        fake.received().is_empty() && ways == [(1, Way::Begun)]
    };
    assert!((0..40).any(begun_with_nothing_received));
}

#[test]
fn the_ways_count_from_the_first_line_of_a_batch_that_opens_something() {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail"]);
    fake.brings("Mail", Duration::ZERO, window(), tree());
    let actions = Actions { scroll_amount: 3 };
    let mut session = Session::unbound(Mode::Auto, rules(), Limits::default(), actions)
        .with_pause(fake.sleeper())
        .with_clock(fake.clock());
    let lines = batch("open \"Mail\"\nclick \"Save draft\"\nclick \"Save draft\" right");
    let result = session.run_opening(&mut fake, 0, &lines, &mut only);
    let result = result.unwrap();
    assert_eq!(result.stopped, None);
    let ways = [(1, Way::Screen), (2, Way::Behind), (3, Way::Real)];
    assert_eq!(result.ways, ways);
}

#[test]
fn real_input_goes_only_to_the_window_in_front_and_auto_brings_none_there() {
    // What background mode can do needs no front, and moves nothing.
    let behind = || window_tests::desk(false);
    let mut fake = behind();
    let (result, _) = run(Mode::Auto, &Drive::default(), &mut fake, WITHIN[0]);
    assert_eq!(result.stopped, None);
    assert_eq!(
        fake.received(),
        [Received::Action(handle(2), ElementAction::Press)]
    );
    for line in ["type \"hi\"", "click #2 right", "move #2", "drag #2 #4"] {
        let mut fake = behind();
        let (result, _) = run(Mode::Auto, &Drive::default(), &mut fake, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::Refused), "{line}");
        assert_eq!(message(&result), BEHIND, "{line}");
        assert!(fake.received().is_empty(), "{line}");
        assert!(fake.window_changes().is_empty(), "{line}");
    }
    // `window front` does, and only it.
    let mut fake = behind();
    let lines = "window front\nclick #2 right";
    let (result, _) = run(Mode::Auto, &Drive::default(), &mut fake, lines);
    assert_eq!((result.done, result.stopped), (2, None));
    assert!(posted_input(&fake));
}

#[test]
fn a_line_that_was_sent_behind_and_failed_is_not_tried_with_real_input() {
    for code in [
        ErrorCode::Unsupported,
        ErrorCode::StaleRef,
        ErrorCode::NeedsDrive,
        ErrorCode::Io,
    ] {
        let mut fake = desk();
        let mut session = session(Mode::Auto);
        let (number, _) = session.observe(&mut fake).unwrap();
        // The stop key, the element for the way and for the checks, and the
        // stop key again: the call after them is the action itself.
        let failed = Error::new(code, "the app did not take it");
        fake.fail_after(4, failed.clone());
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(result.stopped.map(|stop| stop.error), Some(failed));
        assert!(result.began, "it was sent");
        assert!(fake.received().is_empty(), "{code:?}: nothing was posted");
    }
}

#[test]
fn an_element_that_cannot_be_read_goes_neither_way() {
    let mut fake = desk();
    let mut session = session(Mode::Auto);
    let (number, _) = session.observe(&mut fake).unwrap();
    let gone = Error::new(ErrorCode::StaleRef, "the element is gone");
    fail_after_the_stop_key(&mut fake, Mode::Auto, gone);
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
    assert!(fake.received().is_empty());
}

#[test]
fn the_gate_asks_as_in_drive_mode_whatever_the_setting_allows() {
    for (line, on_password) in [
        // Named with a risk word, pressed behind and clicked for real.
        ("click #3", false),
        ("click #3 right", false),
        ("click #3 double", false),
        ("drag #2 #3", false),
        ("key alt+f4", false),
        ("type \"hunter2\"", true),
        ("set #8 \"hunter2\"", false),
    ] {
        let mut asked = Vec::new();
        for mode in [Mode::Auto, Mode::Drive] {
            let mut fake = if on_password {
                fake_with(tree_focused_on("Password"))
            } else {
                fake()
            };
            fake.answer(Answer::No);
            let (result, _) = run(mode, &allow(Allow::Always), &mut fake, line);
            assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{line}");
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
            assert_eq!(fake.asked().len(), 1, "{mode:?}: {line}");
            let question = fake.asked()[0].0.clone();
            assert!(!question.contains("hunter2"), "{line}");
            asked.push((question, message(&result).to_owned()));
        }
        assert_eq!(asked[0], asked[1], "{line}: the same question and answer");
    }
}

#[test]
fn background_mode_posts_nothing_whatever_the_setting_says() {
    for setting in [Allow::Always, Allow::Ask, Allow::Never] {
        for line in BEYOND {
            let mut fake = desk();
            fake.answer(Answer::Yes);
            let (result, _) = run(Mode::Background, &allow(setting), &mut fake, line);
            assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{line}");
            assert!(fake.received().is_empty(), "{setting:?}: {line}");
            assert!(fake.opened().is_empty() && fake.window_changes().is_empty());
        }
        // Nor does drive mode ask for what the person said yes to with it.
        let mut fake = desk();
        let (result, _) = run(Mode::Drive, &allow(setting), &mut fake, "click #2 right");
        assert_eq!(result.stopped, None, "{setting:?}");
        assert!(posted_input(&fake) && fake.asked().is_empty());
    }
}

#[test]
fn on_the_agents_own_desktop_auto_is_background_mode() {
    let there = |mode, line| {
        let mut session = session(mode)
            .with_person(&allow(Allow::Ask))
            .on_desktop(Desktop::Own)
            .unwrap();
        assert_eq!(session.mode(), Mode::Background);
        assert_eq!(session.real_input(), None);
        let mut fake = desk();
        fake.set_shown(true);
        let (number, _) = session.observe(&mut fake).unwrap();
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        // Neither a question for real input nor any of it.
        assert!(!posted_input(&fake) && fake.asked().is_empty(), "{line}");
        let changes = fake.window_changes().to_vec();
        (result, fake.posted().to_vec(), changes)
    };
    for line in BEYOND.into_iter().chain(WITHIN) {
        let auto = there(Mode::Auto, line);
        assert_eq!(auto, there(Mode::Background, line), "{line}");
    }
    let (typed, posted, _) = there(Mode::Auto, "focus #4\ntype \"hi\"");
    assert_eq!((typed.stopped, posted.is_empty()), (None, false));
}

#[test]
fn the_state_of_real_input_has_one_of_its_words() {
    for (state, word) in [
        (RealInput::Always, "allowed"),
        (RealInput::Ask, "asked"),
        (RealInput::Yes, "allowed"),
        (RealInput::Never, "refused"),
        (RealInput::No("no".to_owned()), "refused"),
    ] {
        assert_eq!(state.word(), word);
        assert!(RealInput::WORDS.contains(&word));
        assert!(state.said().starts_with(word), "{}", state.said());
    }
}
