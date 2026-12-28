//! Every element of a tree that was read, each under a handle and with
//! what it holds: the snapshot of a window (`TreeReader::read`), or of a
//! part of one (`open_list`).

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::IUIAutomationElement;
use windows::core::Result;

use super::held::{self, Holdings};
use super::joined::Joined;
use super::{Kept, alone, columns, left_out, no_id, parts, properties, unloaded};
use crate::cache;

/// What the elements of a tree hold: by runtime id, by their place for
/// those without one (`joined`), the columns of the rows of its lists, and
/// the way to ask one that is in none of them.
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
pub(super) fn element(
    node: &IUIAutomationElement,
    (holdings, joined, rows, no_id): HeldBy<'_>,
    (first, skip): (u64, &[HWND]),
    live: &mut Vec<Kept>,
    inside_password: bool,
) -> Result<RawElement> {
    let mut properties = properties(node)?;
    properties.password |= inside_password;
    let handle = ElementHandle(first + live.len() as u64);
    // The condition in `read` already left password fields out of
    // `holdings`; `alone` leaves out what is inside one, and `no_id` takes
    // nothing that was joined to it.
    let id = cache::runtime_id(node)?;
    let identity = id.as_ref().map(RawElement::identity_of);
    // One without an id is kept as the element that said what it holds.
    let (held, kept) = match &id {
        Some(id) => (Some(holdings.remove(id)), node.clone()),
        None => no_id(
            node,
            &properties,
            joined.and_then(|joined| joined.from.as_ref()),
        ),
    };
    live.push(Kept {
        element: kept,
        password: properties.password,
    });
    let row = id.and_then(|id| rows.remove(&id));
    let mut below = cache::children(node)?;
    // The place of each in the tree, by which it is joined.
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
        .map(|(child, at)| {
            let held = (&mut *holdings, Joined::at(joined, at), &mut *rows, no_id);
            element(child, held, (first, skip), live, properties.password)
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
