//! The commands a caller can write, as data.

use super::key::{KeyPress, Modifiers};

/// Where a command acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// `#12`: element 12 of the latest snapshot.
    Element(u32),
    /// `640,400`: a pixel of the picture `observe` returned of the
    /// session's window, counted from its top left. A session takes one
    /// only while that picture is the one of its current snapshot.
    Point { x: u32, y: u32 },
}

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Button {
    #[default]
    Left,
    Right,
    Middle,
}

/// A scroll direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// One parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Click {
        target: Target,
        button: Button,
        double: bool,
        modifiers: Modifiers,
    },
    Move {
        target: Target,
    },
    Drag {
        from: Target,
        to: Target,
    },
    Scroll {
        /// None scrolls wherever the pointer is.
        target: Option<Target>,
        direction: Direction,
        /// None uses the configured default.
        amount: Option<u32>,
    },
    Type {
        text: String,
    },
    Set {
        element: u32,
        value: String,
    },
    Key {
        presses: Vec<KeyPress>,
    },
    Focus {
        element: u32,
    },
    Open {
        what: String,
    },
    Wait {
        millis: u32,
    },
    Confirm {
        question: String,
    },
}
