//! Reads one element as it is right now, without its children: the one
//! behind a handle, the one that holds keyboard focus, or the one at a
//! screen point. No such read changes anything on screen.

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_Full, IUIAutomationCacheRequest, IUIAutomationElement, TreeScope_Element,
    UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId,
    UIA_ListItemControlTypeId, UIA_NamePropertyId, UIA_NativeWindowHandlePropertyId,
};
use windows::core::Result;

use super::held::{self, Held};
use super::{TreeReader, alone, properties};
use crate::cache::{self, request};

/// The handle of the element `focused` or `at` returns. The counter that
/// numbers a snapshot's elements starts above it, so it names no element
/// kept.
const UNKEPT: ElementHandle = ElementHandle(0);

impl TreeReader {
    /// The element behind `handle` as it is now, in two requests to its
    /// app, or one when it can hold nothing to read (`held::asked`). None
    /// when no window's latest snapshot gave that handle out.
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

    /// The options an open list holds now, in groups or not, each with its
    /// name. None are listed while it is closed.
    pub(crate) fn options(
        &self,
        list: &IUIAutomationElement,
    ) -> Result<Vec<(String, IUIAutomationElement)>> {
        // SAFETY: both are live COM objects, which is all the call needs.
        let read = unsafe { list.BuildUpdatedCache(&self.tree_request) }?;
        let (mut options, mut left) = (Vec::new(), cache::children(&read)?);
        while let Some(node) = left.pop() {
            left.extend(cache::children(&node)?);
            if cache::number(&node, UIA_ControlTypePropertyId)? == UIA_ListItemControlTypeId.0 {
                let name = cache::text(&node, UIA_NamePropertyId)?;
                options.push((name.unwrap_or_default(), node));
            }
        }
        // The last was taken first: two of one name are the page's to tell
        // apart, and the first is the one a person sees first.
        options.reverse();
        Ok(options)
    }

    /// The nearest element above `element` that is a window, and which
    /// window: one request.
    pub(crate) fn window_above(
        &self,
        element: &IUIAutomationElement,
    ) -> Result<Option<(IUIAutomationElement, HWND)>> {
        let place = self.place_request()?;
        let handle = UIA_NativeWindowHandlePropertyId;
        // SAFETY: `automation` is a live COM object and the variant outlives the call.
        let none = unsafe { self.automation.CreatePropertyCondition(handle, &0.into()) }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let is_window = unsafe { self.automation.CreateNotCondition(&none) }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let walker = unsafe { self.automation.CreateTreeWalker(&is_window) }?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        let above = cache::found(unsafe { walker.GetParentElementBuildCache(element, &place) })?;
        let Some(above) = above else {
            return Ok(None);
        };
        let window = cache::number(&above, handle)?;
        Ok(Some((above, HWND(window as isize as *mut _))))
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

    /// `node`, whose cache holds `TREE_PROPERTIES`, with what it holds
    /// when that may be read.
    pub(super) fn single(
        &self,
        node: &IUIAutomationElement,
        handle: ElementHandle,
        inside_password: bool,
    ) -> Result<RawElement> {
        let mut properties = properties(node)?;
        properties.password |= inside_password;
        let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
        let held = if held::asked(control_type, &properties) {
            self.held(node)?
        } else {
            None
        };
        alone(node, &properties, handle, held)
    }

    /// The value of `element` as it is now. None for a password field.
    pub(crate) fn value(&self, element: &IUIAutomationElement) -> Result<Option<String>> {
        Ok(self.held(element)?.and_then(|held| held.value))
    }

    /// What `node` holds, from a request the OS answers only when the
    /// element is not a password field at that moment, as in a snapshot.
    fn held(&self, node: &IUIAutomationElement) -> Result<Option<Held>> {
        // SAFETY: all three are live COM objects, which is all the call needs.
        let holding = unsafe {
            node.FindFirstBuildCache(TreeScope_Element, &self.may_hold, &self.held_request)
        };
        cache::found(holding)?.as_ref().map(held::read).transpose()
    }
}
