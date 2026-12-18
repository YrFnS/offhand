//! Window messages: what background mode posts on the agent's own desktop
//! in place of the pointer and the keyboard, which that desktop lacks.

use super::tree::ElementHandle;
use crate::actions::Key;

/// One thing posted to a window as messages of its own. Each is whole:
/// nothing stays held down between two of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Posted {
    /// A press and a release of the left mouse button at a screen point.
    Click { x: i32, y: i32 },
    /// Characters, in their order, to the element `to`. A line break is
    /// one press of Enter.
    Text { to: ElementHandle, text: String },
    /// A press and a release of one key, with no modifier held, to the
    /// element `to`.
    Key { to: ElementHandle, key: Key },
}
