use super::fixtures::{SCROLL, fake, handle, run, stop_code};
use crate::actions::Direction;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::ElementAction;
use crate::platform::fake::Received;

/// What the platform was asked to do by `lines`, which must all run.
fn acts(lines: &str) -> Vec<Received> {
    let mut fake = fake();
    let result = run(Mode::Background, &mut fake, lines);
    assert_eq!(result.stopped, None, "{lines}");
    fake.received().to_vec()
}

#[test]
fn a_plain_left_click_becomes_a_press() {
    for line in ["click #2", "click #2 left"] {
        let press = Received::Action(handle(2), ElementAction::Press);
        assert_eq!(acts(line), [press], "{line}");
    }
}

#[test]
fn a_scroll_on_an_element_becomes_a_scroll_action() {
    let scroll = |direction, amount| {
        Received::Action(handle(6), ElementAction::Scroll { direction, amount })
    };
    assert_eq!(acts("scroll #6 down 5"), [scroll(Direction::Down, 5)]);
    assert_eq!(
        acts("scroll #6 up"),
        [scroll(Direction::Up, SCROLL)],
        "no amount means the session's default"
    );
}

#[test]
fn set_and_focus_become_element_actions() {
    assert_eq!(
        acts("focus #4\nset #4 \"Sam\""),
        [
            Received::Action(handle(4), ElementAction::Focus),
            Received::Action(handle(4), ElementAction::SetValue("Sam".to_owned())),
        ]
    );
}

#[test]
fn what_needs_the_pointer_or_the_keyboard_needs_drive() {
    for line in [
        r#"type "hi""#,
        "key tab",
        "move #2",
        "drag #2 #4",
        "click #2 right",
        "click #2 middle",
        "click #2 double",
        "click #2 ctrl",
        "scroll down 2",
        // Plain text has no press action, and a button has no scroll action.
        "click #7",
        "scroll #2 down",
    ] {
        let mut fake = fake();
        let result = run(Mode::Background, &mut fake, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
}
