//! A running app and a display, as a platform lists them.

use crate::perception::Bounds;

/// One running app that has at least one window `Platform::windows` lists.
/// An app is one process: two processes of one program are two apps with
/// one name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// The name each of its windows is listed under, which is
    /// `Window::app`: empty when the OS will not say which program it is.
    pub name: String,
    /// The id the OS knows its process by.
    pub pid: u32,
    /// How many of the listed windows are its own. Never zero.
    pub windows: usize,
}

/// One display of the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    /// The number `CaptureTarget::Display` takes for it: its place in the
    /// list as it is now. Once a display is added, removed or moved, a number
    /// kept from before can be another display's.
    pub number: u32,
    /// Its place on the desktop. This is in screen points whatever the
    /// scale is: nothing is to be multiplied or divided by it.
    pub bounds: Bounds,
    /// How large the OS draws things on it, in percent of their plain
    /// size: 100, or 150 for a display set to one and a half times.
    pub scale_percent: u32,
    /// True for the one display the OS calls its main one.
    pub primary: bool,
}
