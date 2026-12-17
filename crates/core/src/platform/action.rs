//! Accessibility actions: what background mode asks of one element.

use crate::actions::Direction;

/// An act the OS performs on one element through its accessibility
/// interface, with no pointer, keyboard focus or clipboard involved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementAction {
    /// What a click or Enter does to the element.
    Press,
    /// Gives the element keyboard focus inside its own window.
    Focus,
    /// Replaces what the element holds.
    SetValue(String),
    /// Scrolls the element's content by `amount` wheel notches.
    Scroll { direction: Direction, amount: u32 },
}
