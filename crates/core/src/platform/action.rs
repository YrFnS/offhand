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
    /// Flips a check box or a switch to its next state.
    Toggle,
    /// Shows what the element holds folded away: a list, a menu, a branch.
    Expand,
    /// Folds it away again.
    Collapse,
    /// Makes the element the selected one of its group.
    Select,
}
