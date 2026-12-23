//! `set` in auto mode where only the keyboard writes the field: real input,
//! and with every check that drive mode makes between two keys.

use std::time::Duration;

use super::auto_tests::allow;
use super::fill_tests::{OTHER, Screen, page};
use super::fixtures::{batch, session, stop_code, window};
use super::front_tests::BEHIND;
use super::{BatchResult, Way};
use crate::config::{Allow, Drive};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::{Answer, RawElement};

const SET: &str = "set #4 \"Sam Ali\"";

fn run(screen: &mut Screen, mode: Mode, drive: &Drive, line: &str) -> BatchResult {
    let mut session = session(mode)
        .with_person(drive)
        .with_pause(screen.fake.sleeper());
    let (number, _) = session.observe(screen).unwrap();
    session.run(screen, number, &batch(line)).unwrap()
}

fn message(result: &BatchResult) -> &str {
    &result.stopped.as_ref().expect("it stopped").error.message
}

/// Such a field, and such a list that is typed into.
fn typed() -> [RawElement; 2] {
    let field = page("To", "To");
    let mut list = field.clone();
    list.children[2].role = Role::ComboBox;
    [field, list]
}

#[test]
fn a_field_that_only_the_keyboard_writes_is_left_to_real_input() {
    for page in typed() {
        for (mode, setting, asked) in [
            (Mode::Background, Allow::Always, 0),
            (Mode::Auto, Allow::Never, 0),
            (Mode::Auto, Allow::Ask, 1),
        ] {
            let mut screen = Screen::new(page.clone());
            screen.fake.answer(Answer::No);
            let result = run(&mut screen, mode, &allow(setting), SET);
            assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{mode:?}");
            // Not even the keyboard focus was given to it.
            assert!(screen.fake.received().is_empty(), "{mode:?} {setting:?}");
            assert_eq!((screen.posted, screen.fake.asked().len()), (0, asked));
        }
        let mut screen = Screen::new(page);
        let result = run(&mut screen, Mode::Auto, &Drive::default(), SET);
        assert_eq!(result.stopped, None);
        assert_eq!(result.ways, [(1, Way::Real)]);
        assert_eq!((&*screen.text, &*screen.elsewhere), ("Sam Ali", ""));
    }
}

#[test]
fn the_typing_ends_where_the_field_or_the_window_no_longer_has_the_keyboard() {
    for page in typed() {
        for mode in [Mode::Auto, Mode::Drive] {
            // The page hands the keyboard to another field after two keys.
            let mut screen = Screen::new(page.clone());
            (screen.moves, screen.reads) = (Some((2, Some(OTHER))), 1);
            let result = run(&mut screen, mode, &Drive::default(), SET);
            assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef), "{mode:?}");
            assert_eq!((&*screen.text, &*screen.elsewhere), ("S", ""), "{mode:?}");
            let cut: &[_] = if mode == Mode::Auto {
                &[(1, Way::Begun)]
            } else {
                &[]
            };
            assert_eq!(result.ways, cut, "{mode:?}");

            // The person brings another window forward while it types: as the
            // page, which put the `/` in itself, shows nothing of that key.
            let mut screen = Screen::new(page.clone());
            screen.shapes = |text| text.replace('/', "").replace("12", "12/");
            let mut behind = window();
            behind.focused = false;
            let after = Duration::from_millis(400);
            screen.fake.set_window_after(after, behind, page.clone());
            let result = run(&mut screen, mode, &Drive::default(), "set #4 \"12/31\"");
            assert_eq!(stop_code(&result), Some(ErrorCode::Refused), "{mode:?}");
            assert!(message(&result).contains(BEHIND), "{result:?}");
            assert_eq!(screen.text, "12/", "{mode:?}");
            assert_eq!(result.ways, cut, "{mode:?}");
        }
    }
}

#[test]
fn the_person_is_asked_for_a_field_that_can_be_typed_into_and_for_no_other() {
    // It needs no place on the screen: it is given the keyboard, not clicked.
    let mut nowhere = page("To", "To");
    nowhere.children[2].bounds = None;
    let mut screen = Screen::new(nowhere);
    screen.fake.answer(Answer::Yes);
    let result = run(&mut screen, Mode::Auto, &allow(Allow::Ask), SET);
    assert_eq!((stop_code(&result), &*screen.text), (None, "Sam Ali"));
    assert_eq!(screen.fake.asked().len(), 1);

    let mut behind = window();
    behind.focused = false;
    for (line, in_front, code) in [
        ("set #4 \"a\\nb\"", true, ErrorCode::Unsupported),
        (SET, false, ErrorCode::Refused),
    ] {
        let mut screen = Screen::new(page("To", "To"));
        if !in_front {
            screen.fake.set_window(behind.clone(), page("To", "To"));
        }
        screen.fake.answer(Answer::Yes);
        let result = run(&mut screen, Mode::Auto, &allow(Allow::Ask), line);
        assert_eq!(stop_code(&result), Some(code), "{line}");
        assert_eq!((screen.posted, screen.fake.asked().len()), (0, 0));
        assert!(screen.fake.received().is_empty(), "{line}");
    }
}
