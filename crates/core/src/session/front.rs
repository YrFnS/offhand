//! Drive mode's last look at the session's window before input is posted.
//!
//! Posted input goes to whatever window is in front and to whatever lies
//! under the pointer, so the session's window must be the one that takes
//! the keys, and must hold every point the line moves the pointer to.

use crate::error::{Error, ErrorCode};
use crate::perception::Bounds;
use crate::platform::{Platform, WindowHandle, WindowState};

/// A point a line moves the pointer to: the middle of element `#id`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Aim {
    pub id: u32,
    pub x: i32,
    pub y: i32,
}

/// What a line is refused with when the session's window is not in front:
/// the answer names `window front`, and `window restore` before it for a
/// window that the platform reads as minimized. Where the platform says
/// that a minimized window may come back in front, `window restore` of
/// one is refused (see `window`), and the answer names `window front`
/// alone, which brings it back there. A platform that cannot say how the
/// window is placed is answered as for a window that is not minimized.
fn behind(platform: &mut dyn Platform, window: WindowHandle) -> Error {
    let placed = platform.window(window, None);
    let minimized = placed.is_ok_and(|placed| placed.state == WindowState::Minimized);
    let (is, first) = if !minimized {
        ("not in front", "run `window front` first")
    } else if platform.restore_takes_front() {
        (
            "minimized",
            "run `window front` first, which brings a minimized window back here",
        )
    } else {
        (
            "minimized",
            "run `window restore` and then `window front` first",
        )
    };
    Error::new(
        ErrorCode::Refused,
        format!(
            "the session's window is {is}, and drive mode posts input only to the window in \
             front and does not bring it there on its own; {first}"
        ),
    )
}

/// Reads `window` as it is right now: `stale_ref` when it is no longer
/// listed, `refused` when it is not the window in front or when one of
/// `aims` lies outside it. `Ok` is its rectangle as listed.
///
/// A window's left and top edges are inside it; its right and bottom
/// edges, at `x + width` and `y + height`, are not. So a window with no
/// width or no height holds no point.
pub(super) fn check(
    platform: &mut dyn Platform,
    window: WindowHandle,
    aims: &[Aim],
) -> Result<Bounds, Error> {
    let listed = platform.windows()?;
    let now = listed
        .iter()
        .find(|listed| listed.handle == window)
        .ok_or_else(|| {
            Error::new(
                ErrorCode::StaleRef,
                "the session's window is gone; observe again",
            )
        })?;
    if !now.focused {
        return Err(behind(platform, window));
    }
    let within = |start: i32, size: u32, at: i32| {
        let start = i64::from(start);
        (start..start + i64::from(size)).contains(&i64::from(at))
    };
    let bounds = now.bounds;
    let inside = |aim: &&Aim| {
        within(bounds.x, bounds.width, aim.x) && within(bounds.y, bounds.height, aim.y)
    };
    match aims.iter().find(|aim| !inside(aim)) {
        Some(aim) => Err(Error::new(
            ErrorCode::Refused,
            format!("#{} lies outside the session's window", aim.id),
        )),
        None => Ok(bounds),
    }
}
