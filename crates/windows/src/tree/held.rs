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
//!
//! A cell of a table in an app on a .NET Framework before 4.8 is such an
//! element too, with no Value pattern and no description. Windows Forms tells
//! MSAA what the cell shows, `(null)` for an empty one, and of a row the text
//! of all its cells, and UI Automation hands that on as the value of its
//! LegacyIAccessible pattern (learn.microsoft.com, "LegacyIAccessible Control
//! Pattern"). So a row with no description holds that.

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::time::Instant;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition, IUIAutomationElement,
    UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_DataItemControlTypeId,
    UIA_DocumentControlTypeId, UIA_E_ELEMENTNOTAVAILABLE, UIA_IsPasswordPropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId, UIA_IsTextPatternAvailablePropertyId,
    UIA_IsValuePatternAvailablePropertyId, UIA_LegacyIAccessibleDescriptionPropertyId,
    UIA_LegacyIAccessibleValuePropertyId, UIA_ListItemControlTypeId, UIA_PROPERTY_ID,
    UIA_RangeValueValuePropertyId, UIA_RuntimeIdPropertyId, UIA_ValueValuePropertyId,
};
use windows::core::{HRESULT, Result};

use super::TreeReader;
use super::columns::ToAsk;
use super::joined::{self, Joined};
use crate::cache;
use crate::mapping::{self, Properties};
use crate::range;

/// What the query fetches of each element it matches.
pub(super) const PROPERTIES: [UIA_PROPERTY_ID; 7] = [
    UIA_RuntimeIdPropertyId,
    UIA_ValueValuePropertyId,
    UIA_LegacyIAccessibleDescriptionPropertyId,
    UIA_LegacyIAccessibleValuePropertyId,
    UIA_IsValuePatternAvailablePropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId,
    UIA_RangeValueValuePropertyId,
];

/// The most UTF-16 units of a text that UI Automation gives as the value of
/// a text box it reads through MSAA. A text box and a rich text box of
/// Windows Forms with 176,427 gave 4,095 on Windows 11. On Windows Server
/// 2025 a text box gave 4,096 and a rich one 4,095. A control that says its
/// value by itself can have more: one of Windows Forms gave 10,008.
pub(crate) const VALUE_UNITS: RangeInclusive<usize> = 4095..=4096;

/// The control types of a row: an item of a list, and an item of a grid.
pub(super) const ROWS: [UIA_CONTROLTYPE_ID; 2] =
    [UIA_ListItemControlTypeId, UIA_DataItemControlTypeId];

/// What the query answered for one element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Held {
    /// What the Value pattern answered, of an element that has the pattern,
    /// or the number of a slider without it (`range`).
    pub value: Option<String>,
    /// What a row says of itself (`said`), or its columns (`columns`).
    pub described: Option<String>,
}

/// What the elements of one window hold, by runtime id.
pub(super) type Holdings = HashMap<Vec<i32>, Held>;

/// Matches an element that is not a password field and either has a value
/// or is a row or a slider.
pub(super) fn condition(automation: &IUIAutomation2) -> Result<IUIAutomationCondition> {
    let is = |property, wanted: VARIANT| {
        // SAFETY: `automation` is a live COM object and the variant outlives the call.
        unsafe { automation.CreatePropertyCondition(property, &wanted) }
    };
    let mut holds = is(UIA_IsValuePatternAvailablePropertyId, true.into())?;
    for kind in ROWS.into_iter().chain(range::ROLES) {
        let is_kind = is(UIA_ControlTypePropertyId, kind.0.into())?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        holds = unsafe { automation.CreateOrCondition(&holds, &is_kind) }?;
    }
    let not_password = is(UIA_IsPasswordPropertyId, false.into())?;
    // SAFETY: all three are live COM objects, which is all the call needs.
    unsafe { automation.CreateAndCondition(&not_password, &holds) }
}

/// `listed` without the password fields: what a request may ask of every
/// element for what it holds.
pub(super) fn no_password(
    automation: &IUIAutomation2,
    listed: &IUIAutomationCondition,
) -> Result<IUIAutomationCondition> {
    let is_none = &false.into();
    // SAFETY: `automation` is a live COM object and the variant outlives the call.
    let none = unsafe { automation.CreatePropertyCondition(UIA_IsPasswordPropertyId, is_none) }?;
    // SAFETY: all three are live COM objects, which is all the call needs.
    unsafe { automation.CreateAndCondition(listed, &none) }
}

/// Whether `condition` matches an element of that control type, from what
/// the tree says of it: whether it is `valued`, which is to have the Value
/// pattern, and whether it is a password field.
pub(super) fn listed(control_type: UIA_CONTROLTYPE_ID, valued: bool, password: bool) -> bool {
    let kinds = || ROWS.into_iter().chain(range::ROLES);
    !password && (valued || kinds().any(|kind| kind == control_type))
}

/// Whether the query is worth a request for one element: it has a value
/// that may be read, or it is a row outside a password field.
pub(super) fn asked(control_type: UIA_CONTROLTYPE_ID, properties: &Properties) -> bool {
    mapping::value_may_be_read(properties) || (!properties.password && ROWS.contains(&control_type))
}

/// What the query answered for `element`, from its cache, which holds
/// `PROPERTIES`.
pub(super) fn read(element: &IUIAutomationElement) -> Result<Held> {
    let numbered = cache::flag(element, UIA_IsRangeValuePatternAvailablePropertyId)?
        && !cache::flag(element, UIA_IsValuePatternAvailablePropertyId)?;
    Ok(Held {
        value: if numbered {
            Some(cache::real(element, UIA_RangeValueValuePropertyId)?.to_string())
        } else {
            cache::text(element, UIA_ValueValuePropertyId)?
        },
        described: said(
            cache::text(element, UIA_LegacyIAccessibleDescriptionPropertyId)?,
            cache::text(element, UIA_LegacyIAccessibleValuePropertyId)?,
        ),
    })
}

/// What a row says that it holds: its description, or without one the value
/// that it has for MSAA (the module's note).
pub(super) fn said(described: Option<String>, value: Option<String>) -> Option<String> {
    let says = |text: &String| !text.is_empty();
    described.filter(says).or_else(|| value.filter(says))
}

/// What the elements of `window` hold, in one request whose tree filter is
/// `condition`. `tree` is what the read just before it answered. The filter
/// leaves out elements below the one asked and never that one, so a window
/// that is a password field itself is not asked.
///
/// The answer is joined to the tree by the runtime id of each element. For
/// a tree with elements that have none and may hold something, the request
/// is `with_elements` in place of `plain`: its answer has every element
/// that is no password field, and those without an id are taken from it
/// (`joined`), which is the second that is returned.
pub(super) fn of_window(
    window: &IUIAutomationElement,
    tree: &IUIAutomationElement,
    (plain, with_elements): (&IUIAutomationCacheRequest, &IUIAutomationCacheRequest),
) -> Result<(Holdings, Option<Joined>)> {
    let mut holdings = Holdings::new();
    if cache::flag(tree, UIA_IsPasswordPropertyId)? {
        return Ok((holdings, None));
    }
    let tree = joined::part(tree, false)?;
    if !tree.lists_one_without_an_id() {
        // SAFETY: both are live COM objects, which is all the call needs.
        let holding = unsafe { window.BuildUpdatedCache(plain) }?;
        gather(&holding, &mut holdings)?;
        return Ok((holdings, None));
    }
    // SAFETY: both are live COM objects, which is all the call needs.
    let holding = unsafe { window.BuildUpdatedCache(with_elements) }?;
    let values = joined::part(&holding, true)?;
    joined::by_id(&values, &mut holdings);
    Ok((holdings, Some(joined::join(&tree, &values))))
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

impl TreeReader {
    /// What the elements of `window` hold: one request for all of them. It
    /// passes every column of every row, so where such rows are most of what
    /// is to `ask`, or anything is in a password field, each other element is
    /// asked alone, and `columns` asks the rows. Nothing is joined by its
    /// place then.
    pub(super) fn holdings(
        &self,
        (hwnd, window): (HWND, &IUIAutomationElement),
        tree: &IUIAutomationElement,
        ask: &ToAsk,
    ) -> Result<(Holdings, Option<Joined>)> {
        let mut others = Vec::new();
        for node in &ask.others {
            others.extend(cache::runtime_id(node)?.map(|id| (id, node)));
        }
        let read = |node: &&IUIAutomationElement| match self.held(node) {
            // It went since the tree was read.
            Err(gone) if gone.code() == HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32) => Ok(None),
            held => held,
        };
        if ask.in_password || ask.rows.len() > ask.others.len() {
            let alone = fill(Holdings::new(), others, || true, read)?;
            return Ok((alone, None));
        }
        let requests = (&self.holdings_request, &self.joined_request);
        let all = || of_window(window, tree, requests);
        let (holdings, by_place) = self.for_long(hwnd, all)?;
        // One that the request said nothing of, as a closed list of Windows
        // Forms, says it when it is asked alone, as it is after a line.
        let end = Instant::now() + self.timeout;
        let holdings = fill(holdings, others, || Instant::now() < end, read)?;
        Ok((holdings, by_place))
    }
}

/// Whether the value an element `held` is the start of a longer one, for all
/// that can be told from it: one that has that many by chance is taken
/// for it too. `platform::whole` reads the rest.
pub(super) fn cut(properties: &Properties, held: &Held) -> bool {
    let full = |value: &String| VALUE_UNITS.contains(&value.encode_utf16().count());
    mapping::value_may_be_read(properties) && held.value.as_ref().is_some_and(full)
}

/// Whether `node` is a document whose text is in its Text pattern and nowhere
/// in the tree, as that of WPF's rich text box is: it has no value, and as a
/// `leaf` nothing below it. From its cache. A web page is a document too, and
/// what it says is below it.
pub(super) fn says_nothing(
    node: &IUIAutomationElement,
    properties: &Properties,
    leaf: bool,
) -> Result<bool> {
    Ok(leaf
        && !properties.password
        && properties.value_read_only.is_none()
        && cache::number(node, UIA_ControlTypePropertyId)? == UIA_DocumentControlTypeId.0
        && cache::flag(node, UIA_IsTextPatternAvailablePropertyId)?)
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
