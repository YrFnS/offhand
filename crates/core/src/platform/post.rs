//! Window messages: what background mode posts on the agent's own desktop
//! in place of the pointer and the keyboard, which that desktop lacks.

use super::tree::ElementHandle;
use crate::actions::{Button, Direction, Key};

/// One thing posted to a window as messages of its own. Each is whole,
/// with nothing held down after it, but for the parts of a drag: core
/// follows each `DragPart::Press` with a `DragPart::Release`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Posted {
    /// A press and a release of a mouse button at a screen point, and
    /// both once more for a double click.
    Click {
        x: i32,
        y: i32,
        button: Button,
        double: bool,
    },
    /// The wheel turned by `amount` notches over a screen point.
    Wheel {
        x: i32,
        y: i32,
        direction: Direction,
        amount: u32,
    },
    /// One part of a drag with the left button, at a screen point.
    Drag { x: i32, y: i32, part: DragPart },
    /// Characters, in their order, to the element `to`. A line break is
    /// one press of Enter.
    Text { to: ElementHandle, text: String },
    /// A press and a release of one key, with no modifier held, to the
    /// element `to`.
    Key { to: ElementHandle, key: Key },
}

/// The parts of a drag, in their order: one press, any number of moves,
/// one release. The moves and the release go to the window that has the
/// mouse since the press, wherever their points are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragPart {
    Press,
    Move,
    Release,
}
