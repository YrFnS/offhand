//! A cache request, and typed reads of what one fetched for an element.
//! Each read is answered from the element's own cache, inside this process.

use std::slice;

use windows::Win32::Foundation::RECT;
use windows::Win32::System::Variant::{VARIANT, VT_ARRAY, VT_BSTR, VT_I4};
use windows::Win32::UI::Accessibility::{
    AutomationElementMode, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement,
    IUIAutomationElementArray, UIA_PROPERTY_ID, UIA_RuntimeIdPropertyId,
};
use windows::core::Result;

/// A cache request for `properties`. `mode` says whether each element it
/// returns keeps its link to the live one, which acting needs and reading
/// does not.
pub(crate) fn request(
    automation: &IUIAutomation2,
    properties: &[UIA_PROPERTY_ID],
    mode: AutomationElementMode,
) -> Result<IUIAutomationCacheRequest> {
    // SAFETY: `automation` is a live COM object, which is all the call needs.
    let request = unsafe { automation.CreateCacheRequest() }?;
    // SAFETY: `request` is a live COM object, which is all the call needs.
    unsafe { request.SetAutomationElementMode(mode) }?;
    for &property in properties {
        // SAFETY: `request` is a live COM object, which is all the call needs.
        unsafe { request.AddProperty(property) }?;
    }
    Ok(request)
}

fn variant(element: &IUIAutomationElement, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    unsafe { element.GetCachedPropertyValue(property) }
}

pub(crate) fn flag(element: &IUIAutomationElement, property: UIA_PROPERTY_ID) -> Result<bool> {
    bool::try_from(&variant(element, property)?)
}

pub(crate) fn number(element: &IUIAutomationElement, property: UIA_PROPERTY_ID) -> Result<i32> {
    i32::try_from(&variant(element, property)?)
}

pub(crate) fn real(element: &IUIAutomationElement, property: UIA_PROPERTY_ID) -> Result<f64> {
    f64::try_from(&variant(element, property)?)
}

/// None when the property holds no string.
pub(crate) fn text(
    element: &IUIAutomationElement,
    property: UIA_PROPERTY_ID,
) -> Result<Option<String>> {
    let variant = variant(element, property)?;
    if variant.vt() != VT_BSTR {
        return Ok(None);
    }
    // SAFETY: the type tag says the union holds a string, and the borrow
    // ends before `variant` is dropped.
    let text = unsafe { &variant.Anonymous.Anonymous.Anonymous.bstrVal };
    Ok(Some(String::from_utf16_lossy(text)))
}

/// The id UI Automation gives an element for as long as it exists, or None
/// when the element has none.
pub(crate) fn runtime_id(element: &IUIAutomationElement) -> Result<Option<Vec<i32>>> {
    let variant = variant(element, UIA_RuntimeIdPropertyId)?;
    if variant.vt().0 != VT_ARRAY.0 | VT_I4.0 {
        return Ok(None);
    }
    // SAFETY: the type tag says the union holds a pointer to an array of
    // 32-bit integers that `variant` owns. Once it is known to be non-null
    // and one-dimensional, it keeps `cElements` integers at `pvData`.
    let id = unsafe {
        let array = variant.Anonymous.Anonymous.Anonymous.parray;
        if array.is_null() || (*array).cDims != 1 || (*array).pvData.is_null() {
            None
        } else {
            let length = (*array).rgsabound[0].cElements as usize;
            Some(slice::from_raw_parts((*array).pvData.cast::<i32>(), length).to_vec())
        }
    };
    Ok(id)
}

pub(crate) fn rectangle(element: &IUIAutomationElement) -> Result<RECT> {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    unsafe { element.CachedBoundingRectangle() }
}

/// The element's children as the cache request fetched them, in order.
pub(crate) fn children(element: &IUIAutomationElement) -> Result<Vec<IUIAutomationElement>> {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    elements(unsafe { element.GetCachedChildren() })
}

/// The element, or the pattern of one, that UI Automation returned.
/// Success with nothing returned is how it reports that there is none.
pub(crate) fn found<T>(returned: Result<T>) -> Result<Option<T>> {
    match returned {
        Ok(returned) => Ok(Some(returned)),
        Err(error) if error.code().is_ok() => Ok(None),
        Err(error) => Err(error),
    }
}

/// The elements of an array UI Automation returned. Success with no array
/// is how it reports none.
pub(crate) fn elements(
    array: Result<IUIAutomationElementArray>,
) -> Result<Vec<IUIAutomationElement>> {
    let array = match array {
        Ok(array) => array,
        Err(error) if error.code().is_ok() => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    // SAFETY: `array` is a live COM object, which is all the call needs.
    let length = unsafe { array.Length() }?;
    (0..length)
        // SAFETY: `array` is a live COM object and `index` is inside it.
        .map(|index| unsafe { array.GetElement(index) })
        .collect()
}
