//! What is posted while a modifier is down. Which keys are down is made up
//! here, and nothing is posted: `post` only notes that it was called.

use std::cell::Cell;
use std::sync::atomic::AtomicU8;

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::ErrorCode;
use offhand_core::platform::{InputEvent, InputKey, Modifier};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

use crate::modifiers::guarded;

const DELETE: InputKey = InputKey::Key(Key::Named(NamedKey::Delete));
const CTRL: InputKey = InputKey::Modifier(Modifier::Ctrl);

/// Whether `event` is posted while the keys `down` are, with the modifiers
/// `ours` held by offhand.
fn goes(event: &InputEvent, ours: &AtomicU8, down: &[VIRTUAL_KEY]) -> bool {
    let posted = Cell::new(false);
    let post = || {
        posted.set(true);
        Ok(())
    };
    let ran = guarded(event, ours, |key| down.contains(&key), post);
    let refused = ran.err().map(|error| error.code);
    let wanted = (!posted.get()).then_some(ErrorCode::Refused);
    assert_eq!(refused, wanted, "{event:?} with {down:?} down");
    posted.get()
}

#[test]
fn no_character_and_no_key_goes_out_while_the_person_holds_a_modifier() {
    let none = AtomicU8::new(0);
    let presses = [
        InputEvent::Text("a".to_owned()),
        InputEvent::KeyDown(DELETE),
        InputEvent::KeyDown(CTRL),
    ];
    for event in &presses {
        for key in [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN] {
            assert!(!goes(event, &none, &[key]), "{event:?}, {key:?}");
        }
    }
    for event in &presses {
        assert!(goes(event, &AtomicU8::new(0), &[]), "{event:?}");
    }
}

#[test]
fn a_release_and_the_mouse_always_go_out() {
    let none = AtomicU8::new(0);
    let wheel = InputEvent::Wheel {
        direction: Direction::Down,
        amount: 1,
    };
    for event in [
        InputEvent::KeyUp(DELETE),
        InputEvent::KeyUp(CTRL),
        InputEvent::ButtonUp(Button::Left),
        InputEvent::ButtonDown(Button::Left),
        InputEvent::PointerMove { x: 1, y: 1 },
        wheel,
    ] {
        assert!(goes(&event, &none, &[VK_SHIFT]), "{event:?}");
    }
}

#[test]
fn a_modifier_offhand_holds_is_its_own_until_it_lets_go() {
    let ours = AtomicU8::new(0);
    assert!(goes(&InputEvent::KeyDown(CTRL), &ours, &[]));
    let delete = InputEvent::KeyDown(DELETE);
    assert!(goes(&delete, &ours, &[VK_CONTROL]));
    // The person's Shift beside it makes another shortcut.
    assert!(!goes(&delete, &ours, &[VK_CONTROL, VK_SHIFT]));
    assert!(goes(&InputEvent::KeyUp(CTRL), &ours, &[]));
    assert!(!goes(&delete, &ours, &[VK_CONTROL]));
}

#[test]
fn a_modifier_offhand_lets_go_of_is_waited_for_until_it_reads_as_up() {
    let looks = Cell::new(0);
    let down = |key| {
        looks.set(looks.get() + usize::from(key == VK_CONTROL));
        key == VK_CONTROL && looks.get() < 3
    };
    let release = InputEvent::KeyUp(CTRL);
    let released = guarded(&release, &AtomicU8::new(1), down, || Ok(()));
    assert_eq!((released, looks.get()), (Ok(()), 3));
}
