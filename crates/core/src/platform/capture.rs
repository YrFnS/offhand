//! What a platform is asked to take a picture of, and the pixels it hands
//! back.

use super::window::WindowHandle;
use crate::perception::Bounds;

/// The part of the screen a capture shows (`Platform::capture`).
///
/// A capture fails with `unsupported` when the OS will not give the pixels:
/// the window is minimised, or its app keeps its content out of captures. A
/// display number that names no display is `stale_ref`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTarget {
    /// One window as itself, without what covers it on screen.
    Window(WindowHandle),
    /// One whole display, by its number: 1 is the main display, and the
    /// others follow from left to right, then from top to bottom.
    Display(u32),
}

/// Pixels as a platform captured them, before core caps their size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    /// The place on screen the pixels show, in screen points.
    pub bounds: Bounds,
    /// The picture's size in pixels: the size of `bounds` where a point is
    /// a pixel, and larger where a display packs several pixels into one
    /// point.
    pub width: u32,
    pub height: u32,
    /// Red, green and blue, one byte each, row by row from the top left:
    /// `width * height * 3` bytes.
    pub rgb: Vec<u8>,
}
