use super::fixtures::{SCROLL, fake, fake_with, handle, run, stop_code, tree_with};
use crate::actions::{Button, Direction, Key, NamedKey};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::fake::Received;
use crate::platform::{ElementAction, InputEvent, InputKey, Modifier};

/// The input events `lines` posted, which must all run.
fn events(lines: &str) -> Vec<InputEvent> {
    let mut fake = fake();
    let result = run(Mode::Drive, &mut fake, lines);
    assert_eq!(result.stopped, None, "{lines}");
    fake.received()
        .iter()
        .map(|received| match received {
            Received::Input(event) => event.clone(),
            Received::Action(..) => panic!("{lines} asked for an accessibility action"),
        })
        .collect()
}

fn to(x: i32, y: i32) -> InputEvent {
    InputEvent::PointerMove { x, y }
}

fn down(key: InputKey) -> InputEvent {
    InputEvent::KeyDown(key)
}

fn up(key: InputKey) -> InputEvent {
    InputEvent::KeyUp(key)
}

const CTRL: InputKey = InputKey::Modifier(Modifier::Ctrl);
const SHIFT: InputKey = InputKey::Modifier(Modifier::Shift);
const LEFT_DOWN: InputEvent = InputEvent::ButtonDown(Button::Left);
const LEFT_UP: InputEvent = InputEvent::ButtonUp(Button::Left);

#[test]
fn a_click_moves_to_the_middle_then_presses_and_releases() {
    assert_eq!(events("click #2"), [to(140, 210), LEFT_DOWN, LEFT_UP]);
}

#[test]
fn modifiers_are_held_around_the_click() {
    assert_eq!(
        events("click #2 ctrl+shift"),
        [
            to(140, 210),
            down(CTRL),
            down(SHIFT),
            LEFT_DOWN,
            LEFT_UP,
            up(SHIFT),
            up(CTRL),
        ]
    );
}

#[test]
fn a_double_click_is_two_presses_of_the_named_button() {
    let (press, release) = (
        InputEvent::ButtonDown(Button::Right),
        InputEvent::ButtonUp(Button::Right),
    );
    assert_eq!(
        events("click #2 right double"),
        [to(140, 210), press.clone(), release.clone(), press, release]
    );
    assert_eq!(
        events("click #2 middle"),
        [
            to(140, 210),
            InputEvent::ButtonDown(Button::Middle),
            InputEvent::ButtonUp(Button::Middle),
        ]
    );
}

#[test]
fn a_drag_holds_the_button_from_one_element_to_the_other() {
    // The end in three moves: two points short of it, one, and there.
    assert_eq!(
        events("drag #2 #6"),
        [
            to(140, 210),
            LEFT_DOWN,
            to(-248, 348),
            to(-249, 349),
            to(-250, 350),
            LEFT_UP
        ]
    );
}

#[test]
fn move_only_moves_the_pointer() {
    assert_eq!(events("move #4"), [to(200, 115)]);
}

#[test]
fn a_scroll_moves_to_its_element_then_turns_the_wheel() {
    let wheel = |direction, amount| InputEvent::Wheel { direction, amount };
    assert_eq!(
        events("scroll #6 down 5"),
        [to(-250, 350), wheel(Direction::Down, 5)]
    );
    assert_eq!(
        events("scroll #6 up"),
        [to(-250, 350), wheel(Direction::Up, SCROLL)],
        "no amount: the one in the settings"
    );
}

#[test]
fn a_scroll_that_names_no_place_is_refused_before_any_input() {
    // The pointer may be over another window, and the wheel turns there.
    // Each mode says the same, and none sends the agent to another mode.
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let mut fake = fake();
        let result = run(mode, &mut fake, "scroll up\nclick #2");
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
        let error = result.stopped.expect("the batch stopped").error;
        assert_eq!(error.code, ErrorCode::Refused, "{mode:?}");
        assert_eq!(
            error.message,
            "a scroll that names no place turns the wheel wherever the pointer is, which may be \
             over another window; name the element to scroll, as in `scroll #20 down`"
        );
        assert!(fake.received().is_empty());
    }
}

#[test]
fn type_sends_each_character_as_its_own_event() {
    let typed = |text: &str| InputEvent::Text(text.to_owned());
    assert_eq!(
        events(r#"type "hé\n""#),
        [typed("h"), typed("é"), typed("\n")]
    );
}

#[test]
fn a_line_break_of_two_characters_is_typed_as_one_event() {
    let typed = |text: &str| InputEvent::Text(text.to_owned());
    assert_eq!(
        events(r#"type "a\r\nb\rc\n""#),
        [
            typed("a"),
            typed("\n"),
            typed("b"),
            typed("\r"),
            typed("c"),
            typed("\n"),
        ]
    );
}

#[test]
fn key_sends_each_press_with_its_modifiers_and_repeat_count() {
    let t = InputKey::Key(Key::Char('t'));
    let tab = InputKey::Key(Key::Named(NamedKey::Tab));
    assert_eq!(
        events("key ctrl+shift+t tab*2"),
        [
            down(CTRL),
            down(SHIFT),
            down(t),
            up(t),
            up(SHIFT),
            up(CTRL),
            down(tab),
            up(tab),
            down(tab),
            up(tab),
        ]
    );
}

#[test]
fn set_and_focus_stay_accessibility_actions() {
    let mut fake = fake();
    let result = run(Mode::Drive, &mut fake, "focus #4\nset #4 \"Sam\"");
    assert_eq!(result.stopped, None);
    assert_eq!(
        fake.received(),
        [
            Received::Action(handle(4), ElementAction::Focus),
            Received::Action(handle(4), ElementAction::SetValue("Sam".to_owned())),
        ]
    );
}

#[test]
fn an_element_with_no_place_on_screen_is_refused_before_any_input() {
    // The drag would start on a real element; nothing of it is posted.
    for line in ["click #7", "move #7", "scroll #7 down", "drag #2 #7"] {
        let mut fake = fake();
        let result = run(Mode::Drive, &mut fake, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::Refused), "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
}

#[test]
fn an_empty_rectangle_is_no_place_on_screen() {
    let flat = tree_with("Save draft", |save| {
        save.bounds = Some(Bounds {
            x: 100,
            y: 200,
            width: 80,
            height: 0,
        });
    });
    let mut fake = fake_with(flat);
    let result = run(Mode::Drive, &mut fake, "click #2");
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(fake.received().is_empty());
}
