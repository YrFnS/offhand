//! Raw input events: what drive mode posts to the desktop.

use crate::actions::{Button, Direction, Key};

/// One modifier key. `Meta` is Command on macOS and the logo key elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Meta,
}

/// A key that can be held down and let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKey {
    Key(Key),
    Modifier(Modifier),
}

/// One event, posted as if the user's own mouse or keyboard made it. A
/// press is two events, so the caller can guarantee the release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    /// Moves the pointer to a place in screen points.
    PointerMove {
        x: i32,
        y: i32,
    },
    ButtonDown(Button),
    ButtonUp(Button),
    /// Turns the wheel by `amount` notches where the pointer is.
    Wheel {
        direction: Direction,
        amount: u32,
    },
    KeyDown(InputKey),
    KeyUp(InputKey),
    /// Types the text as Unicode, whatever the keyboard layout.
    Text(String),
}
