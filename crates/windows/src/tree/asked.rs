//! What a read asks of every element, and what the answers say of one.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    ExpandCollapseState, IUIAutomationElement, ToggleState, UIA_AriaRolePropertyId,
    UIA_BoundingRectanglePropertyId, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId, UIA_FrameworkIdPropertyId,
    UIA_GridColumnCountPropertyId, UIA_GridRowCountPropertyId, UIA_HasKeyboardFocusPropertyId,
    UIA_IsEnabledPropertyId, UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_IsInvokePatternAvailablePropertyId, UIA_IsItemContainerPatternAvailablePropertyId,
    UIA_IsKeyboardFocusablePropertyId, UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId, UIA_IsScrollPatternAvailablePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId, UIA_IsTextPatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
    UIA_NamePropertyId, UIA_NativeWindowHandlePropertyId, UIA_PROPERTY_ID,
    UIA_RangeValueIsReadOnlyPropertyId, UIA_RuntimeIdPropertyId,
    UIA_ScrollHorizontallyScrollablePropertyId, UIA_ScrollVerticalScrollPercentPropertyId,
    UIA_ScrollVerticalViewSizePropertyId, UIA_ScrollVerticallyScrollablePropertyId,
    UIA_SelectionItemIsSelectedPropertyId, UIA_ToggleToggleStatePropertyId,
    UIA_ValueIsReadOnlyPropertyId,
};
use windows::core::Result;

use crate::behind;
use crate::cache;
use crate::dates::is_picker;
use crate::mapping::{self, Properties, Setting};
use crate::range;

/// What the tree request fetches for every element. What an element holds
/// is absent on purpose: see `TreeReader::read`. `page` reads the framework
/// id, `left_out` the window an element is, `look` whether it is off screen,
/// `columns` that and how many columns it has, and `unloaded` that, how many
/// rows it has and how much of its height it shows. The ARIA role is empty
/// for what is in no web page.
pub(super) const TREE_PROPERTIES: [UIA_PROPERTY_ID; 32] = [
    UIA_RuntimeIdPropertyId,
    UIA_NativeWindowHandlePropertyId,
    UIA_ControlTypePropertyId,
    UIA_FrameworkIdPropertyId,
    UIA_AriaRolePropertyId,
    UIA_NamePropertyId,
    UIA_BoundingRectanglePropertyId,
    UIA_IsOffscreenPropertyId,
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
    UIA_IsTextPatternAvailablePropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId,
    UIA_RangeValueIsReadOnlyPropertyId,
    UIA_IsScrollPatternAvailablePropertyId,
    UIA_ScrollHorizontallyScrollablePropertyId,
    UIA_ScrollVerticallyScrollablePropertyId,
    UIA_ScrollVerticalScrollPercentPropertyId,
    UIA_ScrollVerticalViewSizePropertyId,
    UIA_IsItemContainerPatternAvailablePropertyId,
    UIA_GridColumnCountPropertyId,
    UIA_GridRowCountPropertyId,
];

/// What decides the state and the capabilities of `node`, from its cache,
/// which holds `TREE_PROPERTIES`.
pub(crate) fn properties(node: &IUIAutomationElement) -> Result<Properties> {
    let flag = |property| cache::flag(node, property);
    let number = |property| cache::number(node, property);
    let value_read_only = flag(UIA_IsValuePatternAvailablePropertyId)?
        .then(|| flag(UIA_ValueIsReadOnlyPropertyId))
        .transpose()?;
    let scrolls = flag(UIA_IsScrollPatternAvailablePropertyId)?;
    let down = scrolls && flag(UIA_ScrollVerticallyScrollablePropertyId)?;
    let control_type = UIA_CONTROLTYPE_ID(number(UIA_ControlTypePropertyId)?);
    let framework = cache::text(node, UIA_FrameworkIdPropertyId)?.unwrap_or_default();
    let text = flag(UIA_IsTextPatternAvailablePropertyId)?;
    let setting = if is_picker(number(UIA_NativeWindowHandlePropertyId)?) {
        Setting::Date
    } else {
        mapping::setting(control_type, &framework, value_read_only, text)
    };
    let range = value_read_only.is_none()
        && range::is_one(control_type, &framework)
        && flag(UIA_IsRangeValuePatternAvailablePropertyId)?;
    let range_read_only = range
        .then(|| flag(UIA_RangeValueIsReadOnlyPropertyId))
        .transpose()?;
    let finds_rows = down && flag(UIA_IsItemContainerPatternAvailablePropertyId)?;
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
        value_read_only,
        range,
        setting: setting.or_range(range_read_only).or_row(finds_rows),
        scrollable: down || (scrolls && flag(UIA_ScrollHorizontallyScrollablePropertyId)?),
        scrolled: down
            .then(|| cache::real(node, UIA_ScrollVerticalScrollPercentPropertyId))
            .transpose()?
            .and_then(mapping::percent),
        pressed_behind: behind::listed(&framework, control_type),
    })
}

/// True when `node` is one of the windows `skip` names. An element that is
/// no window, or will not say, is none of them.
pub(super) fn left_out(node: &IUIAutomationElement, skip: &[HWND]) -> bool {
    // Nothing is asked while no window is to be left out.
    let window = || cache::number(node, UIA_NativeWindowHandlePropertyId);
    // A window handle fits in 32 bits, which is how the OS reports it.
    let is = |window: i32| skip.iter().any(|skip| skip.0 as usize as i32 == window);
    !skip.is_empty() && window().is_ok_and(|window| window != 0 && is(window))
}
