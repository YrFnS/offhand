//! Drive mode's last look at the session's window before input is posted.
//!
//! Posted input goes to whatever window is in front and to whatever lies
//! under the pointer, so the session's window must be the one that takes
//! the keys, and must hold every point the line moves the pointer to.

use super::admit::Step;
use super::fresh::Spot;
use super::point::Place;
use crate::error::{Error, ErrorCode};
use crate::perception::Bounds;
use crate::platform::{InputEvent, Platform, WindowHandle, WindowState};

/// A point a line moves the pointer to: the middle of element `#id`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Aim {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    /// The window the element is in, when the session's window owns it.
    pub owned: Option<WindowHandle>,
}

/// The middle of the element, where the pointer goes.
pub(super) fn middle(spot: &Spot) -> Result<Aim, Error> {
    let nowhere = || {
        Error::new(
            ErrorCode::Refused,
            format!("#{} has no place on screen", spot.element.id),
        )
    };
    // An empty rectangle has no middle inside the element.
    let bounds = spot
        .element
        .bounds
        .filter(|bounds| bounds.width > 0 && bounds.height > 0)
        .ok_or_else(nowhere)?;
    let half = |start: i32, size: u32| {
        i32::try_from(i64::from(start) + i64::from(size / 2))
            .ok()
            .ok_or_else(nowhere)
    };
    Ok(Aim {
        id: spot.element.id,
        x: half(bounds.x, bounds.width)?,
        y: half(bounds.y, bounds.height)?,
        owned: spot.window,
    })
}

/// Whether `of`, whose rectangle is `bounds`, is what shows at the point of
/// `aim`, or a menu or a list it has open, which may reach beyond it. A
/// platform that cannot say which window shows leaves the rectangle to
/// decide alone.
fn shows(
    platform: &mut dyn Platform,
    (of, bounds): (WindowHandle, Bounds),
    aim: &Aim,
) -> Result<bool, Error> {
    let shown = match platform.shows_at(of, aim.x, aim.y) {
        Err(cannot_say) if cannot_say.code == ErrorCode::Unsupported => true,
        answer => answer?,
    };
    Ok(shown && bounds.holds(aim.x, aim.y) || platform.popup_at(of, aim.x, aim.y)?)
}

/// `stale_ref` unless `of` still has the keyboard, the one of `window` and
/// the windows it owns that had it when the element the keys go to was
/// judged. A dialog that opens or closes takes the keyboard elsewhere, to
/// an element no check has read.
pub(super) fn same_keyboard(
    platform: &mut dyn Platform,
    window: WindowHandle,
    of: WindowHandle,
) -> Result<(), Error> {
    if platform.keyboard_in(window)? == of {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::StaleRef,
        "a dialog of the session's window opened or closed and the keyboard moved with it, so \
         the rest of the line was not posted; observe again",
    ))
}

/// `refused` unless `of`, a window the session's window owns, holds the
/// point of `aim` and is what shows there: the pointer goes to an element
/// of a menu or a dialog only where a click lands on that very window.
/// `stale_ref` once the window is no longer owned.
fn held(platform: &mut dyn Platform, of: WindowHandle, aim: &Aim) -> Result<(), Error> {
    let bounds = platform.window(of, None)?.bounds;
    if shows(platform, (of, bounds), aim)? {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "#{} is not where its menu or dialog shows: it lies outside it, or another window \
             is on top there",
            aim.id
        ),
    ))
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

/// How many of `aims`, from the first, have had their press when `event` of
/// the line `step` is next and `presses` says whether a button is down. The
/// press may have opened a menu over its element, or show a picture under
/// the pointer of what is dragged, and a platform cannot always say whose
/// such a window is. Before a release it is all of them: `Held` would post
/// that one all the same, and the answer would deny a click that was made.
/// Not before the release of a drag: its end has had no press, and a drag
/// that is refused there lets go where it began (`drag::back`), with nothing
/// dropped that the answer could deny.
pub(super) fn done(step: &Step<'_>, event: &InputEvent, presses: bool, aims: &[Aim]) -> usize {
    let release = matches!(event, InputEvent::ButtonUp(_) | InputEvent::KeyUp(_));
    let drops = matches!((step, event), (Step::Drag { .. }, InputEvent::ButtonUp(_)));
    if release && !drops {
        return aims.len();
    }
    // The other end of a drag may be a point, which is no aim.
    let (Step::Click { on: first, .. } | Step::Drag { from: first, .. }) = step else {
        return 0;
    };
    usize::from(presses && matches!(first, Place::Element(_)))
}

/// Reads `window` as it is right now: `stale_ref` when it is no longer
/// listed, `refused` when it is not the window in front or when one of
/// `aims` lies outside it. `Ok` is its rectangle as listed. An aim at an
/// element of a window it owns is held to that window instead (`held`):
/// the session's window still has to be the one in front, which a
/// platform says of it while a window it owns has the keyboard. An aim at
/// an element of its own is `refused` where another window shows, a dialog
/// it owns or one of any other program, as a point a line names is.
///
/// What shows over the first `done` of `aims` (`done`) is not asked, but
/// while the window owns another: a dialog that a press opened ends the line.
///
/// A window's left and top edges are inside it; its right and bottom
/// edges, at `x + width` and `y + height`, are not. So a window with no
/// width or no height holds no point.
pub(super) fn check(
    platform: &mut dyn Platform,
    window: WindowHandle,
    (aims, done): (&[Aim], usize),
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
    let bounds = now.bounds;
    for aim in aims {
        if let Some(of) = aim.owned {
            held(platform, of, aim)?;
        }
    }
    let own = || {
        aims.iter()
            .enumerate()
            .filter(|(_, aim)| aim.owned.is_none())
    };
    for (_, aim) in own() {
        if !bounds.holds(aim.x, aim.y) && !platform.popup_at(window, aim.x, aim.y)? {
            return Err(Error::new(
                ErrorCode::Refused,
                format!("#{} lies outside the session's window", aim.id),
            ));
        }
    }
    // A click on what another window covers would land on that window, on
    // an element no check has read.
    for (at, aim) in own() {
        if at < done && platform.owned(window)?.is_empty() {
            continue;
        }
        if !shows(platform, (window, bounds), aim)? {
            return Err(covered(aim));
        }
    }
    Ok(bounds)
}

/// What an aim at an element that does not show is refused with. No
/// platform says which window is there, so the answer holds for each.
fn covered(aim: &Aim) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "#{} does not show at its middle, where the pointer goes: another window is on top \
             there, or the place is off the screen. Act on a dialog or a menu of the session's \
             window first; move the window of another program, or the session's, out of the way",
            aim.id
        ),
    )
}
