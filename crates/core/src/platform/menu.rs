//! What an open menu does to what a window is sent.

/// What `Platform::menu` says of one window right now.
///
/// An open menu can run a loop of its own in its app, and that loop takes
/// the keys and the clicks of the app whichever of its windows they were
/// sent to: on Windows, a key posted to a text field moved the highlight
/// of the menu, Enter chose the highlighted item, and a letter the item
/// with that access key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// No menu takes what the window is sent.
    Closed,
    /// The window is itself an open menu.
    Itself,
    /// A menu is open that takes what the window is sent, in the place of
    /// the element it was meant for.
    Over,
    /// A menu is open that the app draws and runs itself, in a window that
    /// may be this one. It takes the keys of the app as the others do, and
    /// Escape closes it. A click goes where it was sent.
    Keys,
}
