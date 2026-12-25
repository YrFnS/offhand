//! What an element holds, asked for apart from the tree in one query that
//! the OS answers only for elements that are not password fields: the
//! value the Value pattern gives, and for a row of a list the text of its
//! columns.
//!
//! A list view of the system's controls in report mode gives a row no Value
//! pattern: the row is one element whose name is its first column. Its other
//! columns are texts below it (see `columns`), but where UI Automation reads
//! the list through MSAA they are in its description and nowhere else, each
//! as its header, a colon and its text (read from System Information on
//! Windows 11, class `SysListView32`: the row "System Type" is described as
//! `Value: x64-based PC`). So a row that has no value of its own holds its
//! description. Which element is a row is told from its control type, never
//! from the name of an app, and no other element's description is asked
//! for: elsewhere it is help text (a title bar's Close button is described
//! as "Closes the window"), not content.

use std::collections::HashMap;

use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition, IUIAutomationElement,
    UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_DataItemControlTypeId,
    UIA_IsPasswordPropertyId, UIA_IsValuePatternAvailablePropertyId,
    UIA_LegacyIAccessibleDescriptionPropertyId, UIA_ListItemControlTypeId, UIA_PROPERTY_ID,
    UIA_RuntimeIdPropertyId, UIA_ValueValuePropertyId,
};
use windows::core::Result;

use crate::cache;
use crate::mapping::{self, Properties};

/// What the query fetches of each element it matches.
pub(super) const PROPERTIES: [UIA_PROPERTY_ID; 3] = [
    UIA_RuntimeIdPropertyId,
    UIA_ValueValuePropertyId,
    UIA_LegacyIAccessibleDescriptionPropertyId,
];

/// The control types of a row: an item of a list, and an item of a grid.
pub(super) const ROWS: [UIA_CONTROLTYPE_ID; 2] =
    [UIA_ListItemControlTypeId, UIA_DataItemControlTypeId];

/// What the query answered for one element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Held {
    /// What the Value pattern answered, of an element that has the pattern.
    pub value: Option<String>,
    /// The element's description, or the columns of a row (`columns`).
    pub described: Option<String>,
}

/// What the elements of one window hold, by runtime id.
pub(super) type Holdings = HashMap<Vec<i32>, Held>;

/// Matches an element that is not a password field and either has a value
/// or is a row.
pub(super) fn condition(automation: &IUIAutomation2) -> Result<IUIAutomationCondition> {
    let is = |property, wanted: VARIANT| {
        // SAFETY: `automation` is a live COM object and the variant outlives the call.
        unsafe { automation.CreatePropertyCondition(property, &wanted) }
    };
    let mut holds = is(UIA_IsValuePatternAvailablePropertyId, true.into())?;
    for row in ROWS {
        let is_row = is(UIA_ControlTypePropertyId, row.0.into())?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        holds = unsafe { automation.CreateOrCondition(&holds, &is_row) }?;
    }
    let not_password = is(UIA_IsPasswordPropertyId, false.into())?;
    // SAFETY: all three are live COM objects, which is all the call needs.
    unsafe { automation.CreateAndCondition(&not_password, &holds) }
}

/// Whether the query is worth a request for one element: it has a value
/// that may be read, or it is a row outside a password field.
pub(super) fn asked(control_type: UIA_CONTROLTYPE_ID, properties: &Properties) -> bool {
    !properties.password && (properties.value_read_only.is_some() || ROWS.contains(&control_type))
}

/// What the query answered for `element`, from its cache, which holds
/// `PROPERTIES`.
pub(super) fn read(element: &IUIAutomationElement) -> Result<Held> {
    Ok(Held {
        value: cache::text(element, UIA_ValueValuePropertyId)?,
        described: cache::text(element, UIA_LegacyIAccessibleDescriptionPropertyId)?,
    })
}

/// What the elements of `window` hold, in one request whose tree filter is
/// `condition`. `tree` is what the read just before it answered. The filter
/// leaves out elements below the one asked and never that one, so a window
/// that is a password field itself is not asked.
pub(super) fn of_window(
    window: &IUIAutomationElement,
    tree: &IUIAutomationElement,
    request: &IUIAutomationCacheRequest,
) -> Result<Holdings> {
    let mut holdings = Holdings::new();
    if !cache::flag(tree, UIA_IsPasswordPropertyId)? {
        // SAFETY: both are live COM objects, which is all the call needs.
        let holding = unsafe { window.BuildUpdatedCache(request) }?;
        gather(&holding, &mut holdings)?;
    }
    Ok(holdings)
}

/// Puts what `node` and the elements below it hold into `holdings`, from
/// their cache: no request to the window's app.
fn gather(node: &IUIAutomationElement, holdings: &mut Holdings) -> Result<()> {
    if let Some(id) = cache::runtime_id(node)? {
        holdings.insert(id, read(node)?);
    }
    for child in cache::children(node)? {
        gather(&child, holdings)?;
    }
    Ok(())
}

/// What a snapshot lists as the element's value. An element with the Value
/// pattern has what the pattern answered, as its content
/// (`mapping::content`), whatever else it is. A row without the pattern has
/// its description, when that says anything. Every other element has none,
/// and so has a password field and whatever is inside one.
pub(super) fn content(
    control_type: UIA_CONTROLTYPE_ID,
    framework: &str,
    properties: &Properties,
    held: Held,
) -> Option<String> {
    if mapping::value_may_be_read(properties) {
        let value = held.value?;
        Some(mapping::content(control_type, framework, value))
    } else if asked(control_type, properties) {
        held.described.filter(|columns| !columns.is_empty())
    } else {
        None
    }
}

/// `holdings`, and what `read` gives of each of `asked` that it lacks, for as
/// long as `in_time` holds.
pub(super) fn fill<T>(
    mut holdings: Holdings,
    asked: Vec<(Vec<i32>, T)>,
    in_time: impl Fn() -> bool,
    read: impl Fn(&T) -> Result<Option<Held>>,
) -> Result<Holdings> {
    for (id, node) in asked {
        if !holdings.contains_key(&id)
            && in_time()
            && let Some(held) = read(&node)?
        {
            holdings.insert(id, held);
        }
    }
    Ok(holdings)
}
