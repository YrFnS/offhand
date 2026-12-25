//! The part of a window that shows. Windows puts a border around a window
//! that can be resized, which belongs to its rectangle and shows nothing.

use offhand_core::perception::Bounds;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};

use crate::mapping;

/// The rectangle the compositor draws `hwnd` in, which leaves that border
/// out, in the pixels of the screen. None where it does not say.
pub(crate) fn drawn(hwnd: HWND) -> Option<RECT> {
    let mut drawn = RECT::default();
    // SAFETY: this attribute is one `RECT`, and the pointer and size
    // passed are those of `drawn`.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut drawn).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some(drawn)
}

/// The part of `whole`, the rectangle of `hwnd`, that shows: all of it where
/// the compositor does not say.
pub(crate) fn visible(hwnd: HWND, whole: Bounds) -> Bounds {
    let drawn = drawn(hwnd).and_then(mapping::bounds);
    drawn.map_or(whole, |drawn| shared(whole, drawn))
}

/// The part of `whole` that `drawn` covers too, and all of `whole` when that
/// is nothing: the window moved between the two questions.
pub(crate) fn shared(whole: Bounds, drawn: Bounds) -> Bounds {
    let along = |(start, size): (i32, u32), (from, long): (i32, u32)| {
        let end = |start: i32, size: u32| i64::from(start) + i64::from(size);
        let first = start.max(from);
        let left = end(start, size).min(end(from, long)) - i64::from(first);
        let left = u32::try_from(left).ok().filter(|left| *left > 0)?;
        Some((first, left))
    };
    let across = along((whole.x, whole.width), (drawn.x, drawn.width));
    let down = along((whole.y, whole.height), (drawn.y, drawn.height));
    let (Some((x, width)), Some((y, height))) = (across, down) else {
        return whole;
    };
    Bounds {
        x,
        y,
        width,
        height,
    }
}
