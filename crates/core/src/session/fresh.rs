//! The screen as it is at the moment of acting, read through the platform.
//!
//! A snapshot may be seconds old. What a line acts on is read again here,
//! so the checks judge these answers and not the snapshot's.

use super::background;
use super::point::Frame;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Snapshot};
use crate::platform::{ElementHandle, Platform, RawElement, WindowHandle};

/// An element a line names, as the platform described it just now, with
/// the handle the platform knows it by.
#[derive(Debug, Clone)]
pub(super) struct Spot {
    pub element: Element,
    pub handle: ElementHandle,
    /// The window that holds it, when that is one the session's window
    /// owns, as a menu or a dialog of it. None for the session's own.
    pub window: Option<WindowHandle>,
    /// Whether the snapshot lists another control with a risk word where a
    /// press on this one goes (`covered`).
    pub risky_there: bool,
    /// What the texts in it say that have a risk word: they are part of it.
    pub texts: Vec<String>,
}

/// Reads `#id` again. The snapshot says which element the id names; it
/// must still be there, with the role and the name the snapshot listed.
/// One of a window the session's window owned is asked about first: the
/// platform must name that window as owned by it still.
pub(super) fn named(
    platform: &mut dyn Platform,
    snapshot: Option<&Snapshot>,
    id: u32,
) -> Result<Spot, Error> {
    read_as(platform, snapshot, id, still)
}

/// `named`, with `same` to say whether the element read now is the one the
/// snapshot listed.
pub(super) fn read_as(
    platform: &mut dyn Platform,
    snapshot: Option<&Snapshot>,
    id: u32,
    same: impl FnOnce(&Element, &RawElement) -> Result<(), Error>,
) -> Result<Spot, Error> {
    let listed = snapshot.and_then(|snapshot| Some((snapshot.element(id)?, snapshot.handle(id)?)));
    let (seen, handle) = listed.ok_or_else(|| {
        Error::new(
            ErrorCode::InvalidCommand,
            format!("the snapshot has no element #{id}"),
        )
    })?;
    let owned = snapshot.and_then(|snapshot| snapshot.owned(id));
    if let Some((window, owner)) = owned
        && !platform.owned(owner)?.contains(&window)
    {
        return Err(stale(
            id,
            "was in a menu or a dialog that the session's window no longer has",
        ));
    }
    let now = platform.element(handle).map_err(|error| {
        if error.code == ErrorCode::StaleRef {
            stale(id, "is gone")
        } else {
            error
        }
    })?;
    same(seen, &now)?;
    Ok(Spot {
        element: Element::read(id, seen.depth, now),
        handle,
        window: owned.map(|(window, _)| window),
        risky_there: false,
        texts: Vec::new(),
    })
}

/// `stale_ref` unless `now` has the role and the name `seen` was listed
/// with: by those two an element read again is the one a ref names.
pub(super) fn still(seen: &Element, now: &RawElement) -> Result<(), Error> {
    if now.role == seen.role && now.name == seen.name {
        return Ok(());
    }
    Err(stale(seen.id, "is no longer what the snapshot listed"))
}

/// `stale_ref` unless the element of `spot` reads right now as the line's
/// checks read it a moment ago: the same role and name, at the same place.
pub(super) fn there(platform: &mut dyn Platform, spot: &Spot) -> Result<(), Error> {
    let now = platform.element(spot.handle)?;
    still(&spot.element, &now)?;
    if now.bounds == spot.element.bounds {
        return Ok(());
    }
    Err(stale(spot.element.id, "is no longer where it was"))
}

pub(super) fn stale(id: u32, what: &str) -> Error {
    Error::new(ErrorCode::StaleRef, format!("#{id} {what}; observe again"))
}

/// The element that holds keyboard focus right now, which `type` and `key`
/// act on; None when focus is outside `window`. It need not be in any
/// snapshot, so it carries no id.
pub(super) fn focused(
    platform: &mut dyn Platform,
    window: WindowHandle,
) -> Result<Option<Element>, Error> {
    Ok(platform
        .focused(window)?
        .map(|now| Element::read(0, 0, now)))
}

/// The element that holds keyboard focus, which the `verb` line acts on.
/// Focus outside the session's window stops the line before the gate, a
/// risk shortcut too, and asks nobody: drive mode would send the keys to
/// another window, so it refuses the line, and so does a dry run. Background
/// mode posts no keys, so there the answer is the one it gives with focus
/// inside. On the agent's own desktop `own_input::keys_to` answers instead.
pub(super) fn focused_in(
    platform: &mut dyn Platform,
    frame: Frame,
    verb: &str,
) -> Result<Element, Error> {
    let window = frame.window.ok_or_else(super::own_desktop::no_window)?;
    focused(platform, window)?.ok_or_else(|| match frame.mode {
        Mode::Background => background::keyboard(frame.desktop, verb),
        Mode::DryRun | Mode::Guide | Mode::Auto | Mode::Drive => Error::new(
            ErrorCode::Refused,
            "keyboard focus is outside the session's window, so the keys would go to another one",
        ),
    })
}
