//! Reads one element as it is right now, without its children: the one
//! behind a handle, or the one that holds keyboard focus. Neither read
//! changes anything on screen.

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_Full, IUIAutomationElement, TreeScope_Element, UIA_IsPasswordPropertyId,
    UIA_NativeWindowHandlePropertyId, UIA_ValueValuePropertyId,
};
use windows::core::Result;

use super::{TreeReader, alone, properties, request};
use crate::cache;
use crate::mapping;

/// The handle of the element `focused` returns. The counter that numbers a
/// snapshot's elements starts above it, so it names no element kept.
const FOCUSED: ElementHandle = ElementHandle(0);

impl TreeReader {
    /// The element behind `handle` as it is now, in two requests to its
    /// app, or one when it has no value to read. None when no window's
    /// latest snapshot gave that handle out.
    ///
    /// An element the snapshot treated as a password field stays one,
    /// whatever its app says now.
    pub(crate) fn element(&self, handle: ElementHandle) -> Option<Result<RawElement>> {
        let (_, kept) = self.handles.find(handle.0)?;
        let read = || self.single(&self.refresh(&kept.element)?, handle, kept.password);
        Some(read())
    }

    /// The element that holds keyboard focus, when it is inside the window
    /// `hwnd`; None when focus is elsewhere or nowhere.
    ///
    /// The OS marks a password field, not each part inside it, so the
    /// element and every ancestor up to the window are asked whether they
    /// are one: one request each, up to the desktop when focus is in
    /// another window. Of an element outside `hwnd` nothing else is asked.
    /// Inside it, two more requests read the element, as `element` does.
    pub(crate) fn focused(&self, hwnd: HWND) -> Result<Option<RawElement>> {
        let place = [UIA_IsPasswordPropertyId, UIA_NativeWindowHandlePropertyId];
        let place = request(&self.automation, &place, AutomationElementMode_Full)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let walker = unsafe { self.automation.RawViewWalker() }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let focused = unsafe { self.automation.GetFocusedElementBuildCache(&place) };
        let Some(focused) = cache::found(focused)? else {
            return Ok(None);
        };
        let mut inside_password = false;
        let mut node = focused.clone();
        loop {
            inside_password |= cache::flag(&node, UIA_IsPasswordPropertyId)?;
            // A window handle fits in 32 bits, which is how the OS reports it.
            if cache::number(&node, UIA_NativeWindowHandlePropertyId)? == hwnd.0 as usize as i32 {
                break;
            }
            // SAFETY: all three are live COM objects, which is all the call needs.
            let parent = unsafe { walker.GetParentElementBuildCache(&node, &place) };
            match cache::found(parent)? {
                Some(parent) => node = parent,
                None => return Ok(None),
            }
        }
        self.single(&self.refresh(&focused)?, FOCUSED, inside_password)
            .map(Some)
    }

    /// `node`, whose cache holds `TREE_PROPERTIES`, with its value when it
    /// may be read.
    fn single(
        &self,
        node: &IUIAutomationElement,
        handle: ElementHandle,
        inside_password: bool,
    ) -> Result<RawElement> {
        let mut properties = properties(node)?;
        properties.password |= inside_password;
        let value = if mapping::value_may_be_read(&properties) {
            self.value(node)?
        } else {
            None
        };
        alone(node, &properties, handle, value)
    }

    /// The value of `node`, from a request the OS answers only when the
    /// element is not a password field at that moment, as in a snapshot.
    fn value(&self, node: &IUIAutomationElement) -> Result<Option<String>> {
        // SAFETY: all three are live COM objects, which is all the call needs.
        let valued = unsafe {
            node.FindFirstBuildCache(
                TreeScope_Element,
                &self.has_readable_value,
                &self.value_request,
            )
        };
        match cache::found(valued)? {
            Some(valued) => cache::text(&valued, UIA_ValueValuePropertyId),
            None => Ok(None),
        }
    }
}
