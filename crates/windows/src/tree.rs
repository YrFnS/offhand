//! Reads one window's element tree through UI Automation, in three requests
//! however many elements the window has.

use std::collections::HashMap;
use std::time::Duration;

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, CUIAutomation8, ExpandCollapseState, IUIAutomation2,
    IUIAutomationCacheRequest, IUIAutomationCondition, IUIAutomationElement, ToggleState,
    TreeScope_Subtree, UIA_BoundingRectanglePropertyId, UIA_CONTROLTYPE_ID,
    UIA_ControlTypePropertyId, UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_HasKeyboardFocusPropertyId, UIA_IsEnabledPropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId, UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsKeyboardFocusablePropertyId, UIA_IsPasswordPropertyId,
    UIA_IsScrollPatternAvailablePropertyId, UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
    UIA_NamePropertyId, UIA_PROPERTY_ID, UIA_RuntimeIdPropertyId,
    UIA_ScrollHorizontallyScrollablePropertyId, UIA_ScrollVerticallyScrollablePropertyId,
    UIA_SelectionItemIsSelectedPropertyId, UIA_ToggleToggleStatePropertyId,
    UIA_ValueIsReadOnlyPropertyId, UIA_ValueValuePropertyId,
};
use windows::core::Result;

use crate::cache;
use crate::mapping::{self, Properties};

/// What the tree request fetches for every element. An element's value is
/// absent on purpose: see `TreeReader::read`.
const TREE_PROPERTIES: [UIA_PROPERTY_ID; 20] = [
    UIA_RuntimeIdPropertyId,
    UIA_ControlTypePropertyId,
    UIA_NamePropertyId,
    UIA_BoundingRectanglePropertyId,
    UIA_IsEnabledPropertyId,
    UIA_HasKeyboardFocusPropertyId,
    UIA_IsKeyboardFocusablePropertyId,
    UIA_IsPasswordPropertyId,
    UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId,
    UIA_ToggleToggleStatePropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_SelectionItemIsSelectedPropertyId,
    UIA_IsValuePatternAvailablePropertyId,
    UIA_ValueIsReadOnlyPropertyId,
    UIA_IsScrollPatternAvailablePropertyId,
    UIA_ScrollHorizontallyScrollablePropertyId,
    UIA_ScrollVerticallyScrollablePropertyId,
];

const VALUE_PROPERTIES: [UIA_PROPERTY_ID; 2] = [UIA_RuntimeIdPropertyId, UIA_ValueValuePropertyId];

/// Values of the elements that have one, by runtime id.
type Values = HashMap<Vec<i32>, String>;

pub(crate) struct TreeReader {
    automation: IUIAutomation2,
    /// Fetches a whole subtree of the control view with `TREE_PROPERTIES`.
    tree_request: IUIAutomationCacheRequest,
    /// Fetches `VALUE_PROPERTIES` of one element.
    value_request: IUIAutomationCacheRequest,
    /// Matches an element that has a value and is not a password field.
    has_readable_value: IUIAutomationCondition,
}

impl TreeReader {
    /// `timeout` bounds each wait for an app to answer. COM must stay
    /// initialised on this thread for as long as the reader lives.
    pub(crate) fn new(timeout: Duration) -> Result<Self> {
        // SAFETY: the class id is a valid GUID and COM is initialised on
        // this thread by the caller.
        let automation: IUIAutomation2 =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }?;
        let millis = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        unsafe { automation.SetConnectionTimeout(millis) }?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        unsafe { automation.SetTransactionTimeout(millis) }?;

        let tree_request = request(&automation, &TREE_PROPERTIES)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let control_view = unsafe { automation.ControlViewCondition() }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        unsafe { tree_request.SetTreeFilter(&control_view) }?;
        // SAFETY: `tree_request` is a live COM object, which is all the call needs.
        unsafe { tree_request.SetTreeScope(TreeScope_Subtree) }?;

        let not_password = condition(&automation, UIA_IsPasswordPropertyId, false)?;
        let has_value = condition(&automation, UIA_IsValuePatternAvailablePropertyId, true)?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        let has_readable_value =
            unsafe { automation.CreateAndCondition(&not_password, &has_value) }?;

        Ok(Self {
            value_request: request(&automation, &VALUE_PROPERTIES)?,
            automation,
            tree_request,
            has_readable_value,
        })
    }

    /// The tree of the window `hwnd`, each element under a handle taken from
    /// `next_handle`.
    ///
    /// The values come from a second query that the OS answers only for
    /// elements that are not password fields, so a password's value is
    /// never asked for. The two answers are joined by runtime id.
    pub(crate) fn read(&self, hwnd: HWND, next_handle: &mut u64) -> Result<RawElement> {
        // SAFETY: `automation` is a live COM object; a handle that names no
        // window makes the call fail, not misbehave.
        let window = unsafe { self.automation.ElementFromHandle(hwnd) }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let tree = unsafe { window.BuildUpdatedCache(&self.tree_request) }?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        let valued = unsafe {
            window.FindAllBuildCache(
                TreeScope_Subtree,
                &self.has_readable_value,
                &self.value_request,
            )
        };
        let mut values = Values::new();
        for element in cache::elements(valued)? {
            let value = cache::text(&element, UIA_ValueValuePropertyId)?;
            if let (Some(id), Some(value)) = (cache::runtime_id(&element)?, value) {
                values.insert(id, value);
            }
        }
        element(&tree, &mut values, next_handle, false)
    }
}

/// A cache request for `properties` that keeps no link to the live element:
/// reading needs none.
fn request(
    automation: &IUIAutomation2,
    properties: &[UIA_PROPERTY_ID],
) -> Result<IUIAutomationCacheRequest> {
    // SAFETY: `automation` is a live COM object, which is all the call needs.
    let request = unsafe { automation.CreateCacheRequest() }?;
    // SAFETY: `request` is a live COM object, which is all the call needs.
    unsafe { request.SetAutomationElementMode(AutomationElementMode_None) }?;
    for &property in properties {
        // SAFETY: `request` is a live COM object, which is all the call needs.
        unsafe { request.AddProperty(property) }?;
    }
    Ok(request)
}

fn condition(
    automation: &IUIAutomation2,
    property: UIA_PROPERTY_ID,
    wanted: bool,
) -> Result<IUIAutomationCondition> {
    // SAFETY: `automation` is a live COM object and the variant outlives the call.
    unsafe { automation.CreatePropertyCondition(property, &VARIANT::from(wanted)) }
}

/// `node` and everything below it, parents numbered before children.
/// `inside_password` is true below a password field: whatever sits inside
/// one is treated as a password field too, so no part of it keeps a value.
fn element(
    node: &IUIAutomationElement,
    values: &mut Values,
    next_handle: &mut u64,
    inside_password: bool,
) -> Result<RawElement> {
    let mut properties = properties(node)?;
    properties.password |= inside_password;
    let handle = ElementHandle(*next_handle);
    *next_handle += 1;
    // The condition in `read` already left password fields out of `values`.
    let value = if properties.password || properties.value_read_only.is_none() {
        None
    } else {
        cache::runtime_id(node)?.and_then(|id| values.remove(&id))
    };
    let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
    let children = cache::children(node)?
        .iter()
        .map(|child| element(child, values, next_handle, properties.password))
        .collect::<Result<_>>()?;
    Ok(RawElement {
        handle,
        role: mapping::role(control_type),
        name: cache::text(node, UIA_NamePropertyId)?.unwrap_or_default(),
        value,
        state: mapping::state(&properties),
        bounds: mapping::bounds(cache::rectangle(node)?),
        capabilities: mapping::capabilities(&properties),
        children,
    })
}

fn properties(node: &IUIAutomationElement) -> Result<Properties> {
    let flag = |property| cache::flag(node, property);
    let number = |property| cache::number(node, property);
    Ok(Properties {
        enabled: flag(UIA_IsEnabledPropertyId)?,
        has_keyboard_focus: flag(UIA_HasKeyboardFocusPropertyId)?,
        keyboard_focusable: flag(UIA_IsKeyboardFocusablePropertyId)?,
        password: flag(UIA_IsPasswordPropertyId)?,
        invoke: flag(UIA_IsInvokePatternAvailablePropertyId)?,
        toggle: flag(UIA_IsTogglePatternAvailablePropertyId)?
            .then(|| number(UIA_ToggleToggleStatePropertyId).map(ToggleState))
            .transpose()?,
        expand_collapse: flag(UIA_IsExpandCollapsePatternAvailablePropertyId)?
            .then(|| {
                number(UIA_ExpandCollapseExpandCollapseStatePropertyId).map(ExpandCollapseState)
            })
            .transpose()?,
        selected: flag(UIA_IsSelectionItemPatternAvailablePropertyId)?
            .then(|| flag(UIA_SelectionItemIsSelectedPropertyId))
            .transpose()?,
        value_read_only: flag(UIA_IsValuePatternAvailablePropertyId)?
            .then(|| flag(UIA_ValueIsReadOnlyPropertyId))
            .transpose()?,
        scrollable: flag(UIA_IsScrollPatternAvailablePropertyId)?
            && (flag(UIA_ScrollHorizontallyScrollablePropertyId)?
                || flag(UIA_ScrollVerticallyScrollablePropertyId)?),
    })
}
