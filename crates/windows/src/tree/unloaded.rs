//! Whether a list has rows that its app made no element for.
//!
//! The lists and tables of WPF, and others that find a row by its name (the
//! ItemContainer pattern), may make elements for the rows on screen and a
//! few around them alone. WPF offers that pattern for a list that makes them
//! all too, so it proves nothing by itself: what the list says of how much of
//! it is on screen, or of how many rows it has, is held against the rows in
//! the tree (`LoadedRows`). All of it is in the answer the tree came in.

use std::collections::HashMap;

use offhand_core::platform::LoadedRows;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
    UIA_GridRowCountPropertyId, UIA_IsItemContainerPatternAvailablePropertyId,
    UIA_IsOffscreenPropertyId, UIA_IsScrollPatternAvailablePropertyId,
    UIA_ScrollVerticalViewSizePropertyId, UIA_ScrollVerticallyScrollablePropertyId,
};
use windows::core::Result;

use super::held::ROWS;
use crate::cache;

/// The rows met in a list.
#[derive(Default)]
struct Met {
    loaded: usize,
    /// How many of those on screen have their top at each height.
    tops: HashMap<i32, usize>,
}

/// Whether `node`, with `below` in it, is a list with rows that are not in
/// the tree, from the cache of both, which holds `TREE_PROPERTIES`: no
/// request to its app.
pub(super) fn some_rows(
    node: &IUIAutomationElement,
    below: &[IUIAutomationElement],
) -> Result<bool> {
    let is = |property| cache::flag(node, property);
    // A list that shows all of its height has made all of its rows.
    if !is(UIA_IsItemContainerPatternAvailablePropertyId)?
        || !is(UIA_IsScrollPatternAvailablePropertyId)?
        || !is(UIA_ScrollVerticallyScrollablePropertyId)?
    {
        return Ok(false);
    }
    let mut met = Met::default();
    gather(below, &mut met)?;
    // 0 for a list that is no table.
    let all = cache::number(node, UIA_GridRowCountPropertyId)?;
    let rows = LoadedRows {
        loaded: met.loaded,
        on_screen: met.tops.values().sum(),
        side_by_side: met.tops.values().copied().max().unwrap_or(0),
        all: usize::try_from(all).ok().filter(|all| *all > 0),
        view_percent: cache::real(node, UIA_ScrollVerticalViewSizePropertyId)?,
    };
    Ok(rows.some_missing())
}

/// Takes in the rows among `nodes`, those in a group of rows too, and none
/// that is inside another row.
fn gather(nodes: &[IUIAutomationElement], met: &mut Met) -> Result<()> {
    for node in nodes {
        let kind = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
        if !ROWS.contains(&kind) {
            gather(&cache::children(node)?, met)?;
            continue;
        }
        met.loaded += 1;
        if !cache::flag(node, UIA_IsOffscreenPropertyId)? {
            *met.tops.entry(cache::rectangle(node)?.top).or_default() += 1;
        }
    }
    Ok(())
}
