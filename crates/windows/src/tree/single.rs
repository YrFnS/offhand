//! Reads one element as it is right now, without its children: the one
//! behind a handle, the one that holds keyboard focus, or the one at a
//! screen point. No such read changes anything on screen.

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_Full, IUIAutomationCacheRequest, IUIAutomationElement, TreeScope_Element,
    UIA_IsPasswordPropertyId, UIA_NativeWindowHandlePropertyId, UIA_ValueValuePropertyId,
};
use windows::core::Result;

use super::{TreeReader, alone, properties, request};
use crate::cache;
use crate::mapping;

/// The handle of the element `focused` or `at` returns. The counter that
/// numbers a snapshot's elements starts above it, so it names no element
/// kept.
const UNKEPT: ElementHandle = ElementHandle(0);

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
        let place = self.place_request()?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let focused = unsafe { self.automation.GetFocusedElementBuildCache(&place) };
        let Some(focused) = cache::found(focused)? else {
            return Ok(None);
        };
        let Some(inside_password) = self.inside(&focused, hwnd, &place)? else {
            return Ok(None);
        };
        self.single(&self.refresh(&focused)?, UNKEPT, inside_password)
            .map(Some)
    }

    /// The element at the screen point (`x`, `y`), when it is inside the
    /// window `hwnd`; None when nothing is there, or what is there is of
    /// another window. The point is in the pixels this thread's DPI
    /// awareness makes Windows use.
    ///
    /// One request finds what is at the point, and one more the element a
    /// snapshot would list for it: a part that only the raw view has, such
    /// as the text drawn inside a button, stands for the control it is
    /// part of. Then, as for `focused`, one request for each element above
    /// it says whether it is of `hwnd` and inside a password field, and of
    /// an element outside `hwnd` nothing else is asked. Inside it, one
    /// more request reads the element. Its value is never asked for,
    /// whatever it is: the safety gate judges a role, a name and a state.
    pub(crate) fn at(&self, hwnd: HWND, x: i32, y: i32) -> Result<Option<RawElement>> {
        let place = self.place_request()?;
        // SAFETY: both are live COM objects, and the point goes by value.
        let found = unsafe {
            self.automation
                .ElementFromPointBuildCache(POINT { x, y }, &place)
        };
        let Some(found) = cache::found(found)? else {
            return Ok(None);
        };
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let controls = unsafe { self.automation.ControlViewWalker() }?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        let listed = unsafe { controls.NormalizeElementBuildCache(&found, &place) };
        let Some(found) = cache::found(listed)? else {
            return Ok(None);
        };
        let Some(inside_password) = self.inside(&found, hwnd, &place)? else {
            return Ok(None);
        };
        let node = self.refresh(&found)?;
        let mut properties = properties(&node)?;
        properties.password |= inside_password;
        alone(&node, &properties, UNKEPT, None).map(Some)
    }

    /// A request for what `inside` reads of an element.
    fn place_request(&self) -> Result<IUIAutomationCacheRequest> {
        let place = [UIA_IsPasswordPropertyId, UIA_NativeWindowHandlePropertyId];
        request(&self.automation, &place, AutomationElementMode_Full)
    }

    /// Whether `element`, read with `place`, is the window `hwnd` or
    /// inside it, and then whether it is a password field or inside one.
    /// None when it is of another window: the window is known by its
    /// handle, never by a name. One request for each element above it, up
    /// to the desktop when it is of another window.
    fn inside(
        &self,
        element: &IUIAutomationElement,
        hwnd: HWND,
        place: &IUIAutomationCacheRequest,
    ) -> Result<Option<bool>> {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let walker = unsafe { self.automation.RawViewWalker() }?;
        let mut inside_password = false;
        let mut node = element.clone();
        loop {
            inside_password |= cache::flag(&node, UIA_IsPasswordPropertyId)?;
            // A window handle fits in 32 bits, which is how the OS reports it.
            if cache::number(&node, UIA_NativeWindowHandlePropertyId)? == hwnd.0 as usize as i32 {
                return Ok(Some(inside_password));
            }
            // SAFETY: all three are live COM objects, which is all the call needs.
            let parent = unsafe { walker.GetParentElementBuildCache(&node, place) };
            match cache::found(parent)? {
                Some(parent) => node = parent,
                None => return Ok(None),
            }
        }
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
