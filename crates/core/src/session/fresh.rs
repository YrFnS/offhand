//! The screen as it is at the moment of acting, read through the platform.
//!
//! A snapshot may be seconds old. What a line acts on is read again here,
//! so the checks judge these answers and not the snapshot's.

use crate::error::{Error, ErrorCode};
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
    still(seen, &now)?;
    Ok(Spot {
        element: element(id, seen.depth, now),
        handle,
        window: owned.map(|(window, _)| window),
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

fn stale(id: u32, what: &str) -> Error {
    Error::new(ErrorCode::StaleRef, format!("#{id} {what}; observe again"))
}

/// The element that holds keyboard focus right now, which `type` and `key`
/// act on; None when focus is outside `window`. It need not be in any
/// snapshot, so it carries no id.
pub(super) fn focused(
    platform: &mut dyn Platform,
    window: WindowHandle,
) -> Result<Option<Element>, Error> {
    Ok(platform.focused(window)?.map(|now| element(0, 0, now)))
}

/// `now` as a snapshot lists an element, under `id` at `depth`.
pub(super) fn element(id: u32, depth: u32, now: RawElement) -> Element {
    Element {
        id,
        depth,
        role: now.role,
        name: now.name,
        // As in a snapshot: a password field's value is never kept.
        value: now.value.filter(|_| !now.state.password),
        state: now.state,
        bounds: now.bounds,
        capabilities: now.capabilities,
    }
}
