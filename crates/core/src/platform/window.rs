//! An open window as a platform lists it.

use crate::perception::Bounds;

/// A platform's own name for one window. Core never looks inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowHandle(pub u64);

/// One open top-level window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub handle: WindowHandle,
    /// The name of the app that owns the window.
    pub app: String,
    pub title: String,
    pub bounds: Bounds,
    /// True for the window that receives keyboard input.
    pub focused: bool,
}
