//! What background mode posts on the agent's own desktop: window messages in
//! place of the pointer and the keyboard, which that desktop lacks on
//! Windows. On Linux it is an X server of its own, which has both, and they
//! are used for the one window a post names.

use super::tree::ElementHandle;
use crate::actions::{Button, Direction, Key, Modifiers};

/// One thing posted to a window as messages of its own. Each is whole,
/// with nothing held down after it, but for the parts of a drag: core
/// follows each `DragPart::Press` with a `DragPart::Release` or a
/// `DragPart::LetGo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Posted {
    /// A press and a release of a mouse button at a screen point. `double`
    /// marks the second click of a double click: the first was posted just
    /// before, with the same button at the same point.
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
    /// A `Click` or a `Key` that its app takes with `modifiers` held down. A
    /// platform holds them for the window it posts to alone, and has let go
    /// of them when it returns, however it returns.
    Held {
        modifiers: Modifiers,
        what: Box<Self>,
    },
}

impl Posted {
    /// The element that text or a key goes to.
    pub fn element(&self) -> Option<ElementHandle> {
        match self {
            Self::Text { to, .. } | Self::Key { to, .. } => Some(*to),
            Self::Held { what, .. } => what.element(),
            Self::Click { .. } | Self::Wheel { .. } | Self::Drag { .. } => None,
        }
    }

    /// This, with `modifiers` held down, where there are any.
    #[must_use]
    pub fn held(self, modifiers: Modifiers) -> Self {
        if modifiers.is_empty() {
            return self;
        }
        let what = Box::new(self);
        Self::Held { modifiers, what }
    }
}

/// The parts of a drag, in their order: one press, any number of moves,
/// one release or, in its place, a letting go. A platform refuses the
/// release where a menu has opened, and core then lets go. What follows the
/// press goes to the window that has the mouse since, wherever its point is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragPart {
    Press,
    Move,
    Release,
    /// The end of a drag that is not to drop anything: the pointer goes back
    /// to the point it is posted with, where the button went down, and the
    /// button then comes up at a point that no display shows.
    LetGo,
}
