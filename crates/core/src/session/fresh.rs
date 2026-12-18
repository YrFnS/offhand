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
}

/// Reads `#id` again. The snapshot says which element the id names; it
/// must still be there, with the role and the name the snapshot listed.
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
    let stale =
        |what: &str| Error::new(ErrorCode::StaleRef, format!("#{id} {what}; observe again"));
    let now = platform.element(handle).map_err(|error| {
        if error.code == ErrorCode::StaleRef {
            stale("is gone")
        } else {
            error
        }
    })?;
    if now.role != seen.role || now.name != seen.name {
        return Err(stale("is no longer what the snapshot listed"));
    }
    Ok(Spot {
        element: element(id, seen.depth, now),
        handle,
    })
}

/// The element that holds keyboard focus right now, which `type` and `key`
/// act on. It need not be in any snapshot, so it carries no id.
pub(super) fn focused(platform: &mut dyn Platform, window: WindowHandle) -> Result<Element, Error> {
    let now = platform.focused(window)?.ok_or_else(|| {
        Error::new(
            ErrorCode::Refused,
            "keyboard focus is outside the session's window, so the keys would go to another one",
        )
    })?;
    Ok(element(0, 0, now))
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
