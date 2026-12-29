//! Every element of a tree that was read, each under a handle and with
//! what it holds: the snapshot of a window (`TreeReader::read`), or of a
//! part of one (`open_list`).

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{IUIAutomationElement, UIA_NativeWindowHandlePropertyId};
use windows::core::Result;

use super::held::{self, Holdings};
use super::joined::{self, Joined};
use super::{Kept, alone, columns, hung, left_out, no_id, parts, properties, unloaded};
use crate::cache;

/// What the elements of a tree hold: by runtime id, the second answer's
/// elements for those without one (`joined`), the columns of the rows of
/// its lists, and the way to ask one that is in none of them.
pub(super) type HeldBy<'a> = (
    &'a mut Holdings,
    Option<&'a Joined>,
    &'a mut columns::Rows,
    &'a no_id::Ask<'a>,
);

/// `node` and everything below it, parents numbered before children: an
/// element's handle is `first` plus its place in `live`, where it is kept.
/// A child that is one of the windows `skip` names is left out with all
/// below it. `inside_password` is true below a password field: whatever
/// sits inside one is treated as one too, so no part of it keeps a value.
/// `above` is the nearest window above `node`. A window inside that is hung
/// is one element, with nothing below it (`hung::unread`).
pub(super) fn element(
    node: &IUIAutomationElement,
    (holdings, joined, rows, no_id): HeldBy<'_>,
    (first, skip): (u64, &[HWND]),
    live: &mut Vec<Kept>,
    (inside_password, above): (bool, HWND),
) -> Result<RawElement> {
    let in_tree = cache::children(node)?;
    let id = cache::runtime_id(node)?;
    // In a region that is the second answer's, the element is the answer's
    // from here on: it is kept, and all that is listed is read of it.
    let (node, joined_held) = joined::own(node, joined);
    let mut properties = properties(node)?;
    properties.password |= inside_password;
    let handle = ElementHandle(first + live.len() as u64);
    let window = match cache::number(node, UIA_NativeWindowHandlePropertyId)? {
        0 => above,
        own => HWND(own as isize as *mut _),
    };
    live.push(Kept {
        element: node.clone(),
        password: properties.password,
        window,
        stands_in: false,
    });
    if let Some(unread) = hung::unread(handle, (window, above)) {
        return Ok(unread);
    }
    // The condition in `read` already left password fields out of
    // `holdings`; `alone` leaves out what is inside one, and `no_id` takes
    // nothing that was joined to it.
    let identity = id.as_ref().map(RawElement::identity_of);
    let held = match &id {
        Some(id) => Some(holdings.remove(id)),
        None => no_id(node, &properties, joined_held),
    };
    let row = id.and_then(|id| rows.remove(&id));
    // Those below it, each as it is listed, and its place in the tree.
    let own = |(at, child)| joined::own(child, Joined::at(joined, at)).0.clone();
    let mut below: Vec<_> = in_tree.iter().enumerate().map(own).collect();
    let mut places: Vec<usize> = (0..below.len()).collect();
    if row.is_some() {
        columns::leave_out(&mut below, &mut places)?;
    }
    properties.setting = (properties.setting).or_no_parts(|| parts::any(&below));
    let columns_unread = matches!(row, Some(None)) || held.is_none();
    let rows_unread = unloaded::some_rows(node, &below)?;
    let no_text = held::says_nothing(node, &properties, below.is_empty())?;
    let held = row.unwrap_or(held.flatten());
    let children = (below.iter().zip(places))
        .filter(|(child, _)| !left_out(child, skip))
        .map(|(_, at)| {
            let held = (&mut *holdings, Joined::at(joined, at), &mut *rows, no_id);
            let inside = (properties.password, window);
            element(&in_tree[at], held, (first, skip), live, inside)
        })
        .collect::<Result<_>>()?;
    let mut element = RawElement {
        identity,
        children,
        ..alone(node, &properties, handle, held)?
    };
    element.state.columns_unread = columns_unread;
    element.state.rows_unread = rows_unread;
    element.state.text_unread |= no_text;
    Ok(element)
}
