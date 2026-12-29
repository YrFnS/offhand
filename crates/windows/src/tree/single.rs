//! Reads one element as it is right now, without its children: the one
//! behind a handle, or the one that holds keyboard focus. `point` has the
//! one at a screen point. No such read changes anything on screen.

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_Full, AutomationElementMode_None, IUIAutomationCacheRequest,
    IUIAutomationElement, TreeScope_Children, TreeScope_Element, TreeScope_Subtree,
    UIA_AriaRolePropertyId, UIA_BoundingRectanglePropertyId, UIA_CONTROLTYPE_ID,
    UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId, UIA_CustomControlTypeId,
    UIA_EditControlTypeId, UIA_FrameworkIdPropertyId, UIA_IsPasswordPropertyId,
    UIA_ListItemControlTypeId, UIA_MenuControlTypeId, UIA_NamePropertyId,
    UIA_NativeWindowHandlePropertyId, UIA_SpinnerControlTypeId,
};
use windows::core::Result;

use super::columns;
use super::held::{self, Held};
use super::{TreeReader, hung, properties};
use crate::cache::{self, request};
use crate::mapping::{self, Properties, Setting};
use crate::platform::menu::thread_of;

/// The handle of the element `focused` or `at` (`point`) returns. The counter that
/// numbers a snapshot's elements starts above it, so it names no element
/// kept.
pub(super) const UNKEPT: ElementHandle = ElementHandle(0);

impl TreeReader {
    /// The element behind `handle` as it is now, in two requests to its
    /// app, or one when it can hold nothing to read (`held::asked`), and one
    /// more for a row of the system's own list and one for that list
    /// (`columns`). The first is waited for no longer than the usual time
    /// (`long`). None when no window's latest snapshot gave that handle out.
    ///
    /// An element the snapshot treated as a password field stays one,
    /// whatever its app says now.
    pub(crate) fn element(&self, handle: ElementHandle) -> Option<Result<RawElement>> {
        let (_, kept) = self.handles.find(handle.0)?;
        // The element can have the time of a read of all its window.
        let now = self.refresh_in_time(handle)?;
        Some(now.and_then(|now| self.single(&now, handle, kept.password)))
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
        hung::awake(hwnd)?;
        // The window that has the keyboard, as Windows knows it without the app.
        hung::awake_within(hwnd, thread_of(hwnd).unwrap_or_default().hwndFocus)?;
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

    /// The options an open list of `window` holds now, in groups or not,
    /// each with its name. None are listed while it is closed.
    pub(crate) fn options(
        &self,
        window: HWND,
        list: &IUIAutomationElement,
    ) -> Result<Vec<(String, IUIAutomationElement)>> {
        // SAFETY: both are live COM objects, which is all the call needs.
        let read = || unsafe { list.BuildUpdatedCache(&self.tree_request) };
        let read = self.for_long(window, read)?;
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

    /// `options`, of all that the window `popup` holds.
    pub(crate) fn options_in(&self, popup: HWND) -> Result<Vec<(String, IUIAutomationElement)>> {
        // SAFETY: `automation` is a live COM object; a handle that names no
        // window makes the call fail, not misbehave.
        let all = unsafe { self.automation.ElementFromHandle(popup) }?;
        self.options(popup, &all)
    }

    /// The fields in `element` of `window` as they are right now, itself
    /// among them: what may take a text, and what is for a password. One
    /// request to the app, and no value is asked for.
    pub(crate) fn fields(
        &self,
        window: HWND,
        element: &IUIAutomationElement,
    ) -> Result<Vec<RawElement>> {
        let is = |property, wanted: VARIANT| {
            // SAFETY: `automation` is a live COM object and the variant
            // outlives the call.
            unsafe { self.automation.CreatePropertyCondition(property, &wanted) }
        };
        let mut field = is(UIA_IsPasswordPropertyId, true.into())?;
        // An app's own control is `Role::Other`, which may take a text.
        for kind in [
            UIA_EditControlTypeId,
            UIA_ComboBoxControlTypeId,
            UIA_CustomControlTypeId,
            UIA_SpinnerControlTypeId,
        ] {
            let is_kind = is(UIA_ControlTypePropertyId, kind.0.into())?;
            // SAFETY: all three are live COM objects, which is all the call needs.
            field = unsafe { self.automation.CreateOrCondition(&field, &is_kind) }?;
        }
        // SAFETY: all three are live COM objects, which is all the call needs.
        let find = || unsafe {
            element.FindAllBuildCache(TreeScope_Subtree, &field, &self.element_request)
        };
        let found = self.for_long(window, || cache::elements(find()))?;
        let read = |node: &IUIAutomationElement| alone(node, &properties(node)?, UNKEPT, None);
        found.iter().map(read).collect()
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

    /// Whether another element right beside `element` is at the screen point
    /// `point` as well, as the header of a row is where one of its cells is
    /// scrolled out of view: two requests.
    pub(crate) fn shares(&self, element: &IUIAutomationElement, point: POINT) -> Result<bool> {
        let place = [UIA_BoundingRectanglePropertyId];
        let place = request(&self.automation, &place, AutomationElementMode_None)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let walker = unsafe { self.automation.RawViewWalker() }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let Some(above) = cache::found(unsafe { walker.GetParentElement(element) })? else {
            return Ok(false);
        };
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let any = unsafe { self.automation.RawViewCondition() }?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        let beside = unsafe { above.FindAllBuildCache(TreeScope_Children, &any, &place) };
        let mut there = 0;
        for at in cache::elements(beside)? {
            let shown = cache::rectangle(&at)?;
            let across = (shown.left..shown.right).contains(&point.x);
            there += usize::from(across && (shown.top..shown.bottom).contains(&point.y));
        }
        Ok(there > 1)
    }

    /// Whether the window `hwnd` is a menu to UI Automation, or holds one.
    pub(crate) fn holds_a_menu(&self, hwnd: HWND) -> Result<bool> {
        let (kind, menu) = (UIA_ControlTypePropertyId, UIA_MenuControlTypeId.0.into());
        // SAFETY: `automation` is a live COM object, and the variant
        // outlives the call.
        let menu = unsafe { self.automation.CreatePropertyCondition(kind, &menu) }?;
        // SAFETY: as above, and the window's handle goes by value.
        let root = unsafe { self.automation.ElementFromHandle(hwnd) }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let found = unsafe { root.FindFirst(TreeScope_Subtree, &menu) };
        Ok(cache::found(found)?.is_some())
    }

    /// A request for what `inside` reads of an element, and `point`.
    pub(super) fn place_request(&self) -> Result<IUIAutomationCacheRequest> {
        let place = [
            UIA_IsPasswordPropertyId,
            UIA_NativeWindowHandlePropertyId,
            UIA_ControlTypePropertyId,
            UIA_FrameworkIdPropertyId,
        ];
        request(&self.automation, &place, AutomationElementMode_Full)
    }

    /// Whether `element`, read with `place`, is the window `hwnd` or
    /// inside it, and then whether it is a password field or inside one.
    /// None when it is of another window: the window is known by its
    /// handle, never by a name. One request for each element above it, up
    /// to the desktop when it is of another window.
    pub(super) fn inside(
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
        let parts = || self.parts(node).is_ok_and(|parts| !parts.is_empty());
        properties.setting = properties.setting.or_no_parts(parts);
        let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
        let mut held = None;
        if held::asked(control_type, &properties) {
            held = self.held(node)?;
        }
        if columns::may_be_below(node, &properties)? {
            let request = columns::request(&self.automation)?;
            let window = self
                .window_above(node)?
                .map_or_else(HWND::default, |(_, window)| window);
            let list = columns::List::new(window, self.timeout);
            let held_there = || Ok(held.unwrap_or_default());
            let (name, there) = columns::of_row(node, held_there, &request, &list)?;
            if name != columns::named(node)? {
                return Err(columns::gone());
            }
            held = Some(there);
        }
        let mut read = alone(node, &properties, handle, held)?;
        if properties.setting == Setting::PageDate && !properties.password {
            read.value = self.parts_value(node).or(read.value);
        }
        Ok(read)
    }

    /// The value of `element` as it is now. None for a password field.
    pub(crate) fn value(&self, element: &IUIAutomationElement) -> Result<Option<String>> {
        Ok(self.held(element)?.and_then(|held| held.value))
    }

    /// What the app says about `element` beside its name, which is what a
    /// tooltip of it says in most frameworks: a WPF control gives the text of
    /// its tooltip as its help text, and one of a web page its title as its
    /// description. It is the element's text only where it holds none, so
    /// None for one with a value and for a row, whose value is its columns.
    pub(crate) fn explained(&self, element: &IUIAutomationElement) -> Result<Option<String>> {
        use windows::Win32::UI::Accessibility::IUIAutomationElement6;
        use windows::core::Interface;

        let kind = cache::number(element, UIA_ControlTypePropertyId)?;
        let holds = |value: Option<String>| value.is_some_and(|value| !value.is_empty());
        if held::ROWS.iter().any(|row| row.0 == kind) || holds(self.value(element)?) {
            return Ok(None);
        }
        // SAFETY: `element` is a live COM object, which is all each call
        // needs. The cast fails where UI Automation has no such interface.
        let (help, name) = unsafe { (element.CurrentHelpText()?, element.CurrentName()?) };
        let full = || {
            let newer: IUIAutomationElement6 = element.cast().ok()?;
            // SAFETY: as above.
            unsafe { newer.CurrentFullDescription() }.ok()
        };
        let said = Some(help).filter(|help| !help.is_empty()).or_else(full);
        let said = said.filter(|said| !said.is_empty() && *said != name);
        Ok(said.map(|said| String::from_utf16_lossy(&said)))
    }

    /// What `node` holds, from a request the OS answers only when the
    /// element is not a password field at that moment, as in a snapshot.
    pub(super) fn held(&self, node: &IUIAutomationElement) -> Result<Option<Held>> {
        // SAFETY: all three are live COM objects, which is all the call needs.
        let holding = unsafe {
            node.FindFirstBuildCache(TreeScope_Element, &self.may_hold, &self.held_request)
        };
        cache::found(holding)?.as_ref().map(held::read).transpose()
    }
}

/// `node` without its children. `properties` are its own, after the caller
/// has decided whether it counts as a password field. `held` is what the
/// query for it answered, and gives its value (`held::content`): the same
/// for a snapshot and a read of one element, which both come through here.
pub(super) fn alone(
    node: &IUIAutomationElement,
    properties: &Properties,
    handle: ElementHandle,
    held: Option<Held>,
) -> Result<RawElement> {
    let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
    let name = cache::text(node, UIA_NamePropertyId)?.unwrap_or_default();
    let aria = cache::text(node, UIA_AriaRolePropertyId)?;
    let mut state = mapping::state(properties);
    state.text_unread = held
        .as_ref()
        .is_some_and(|held| held::cut(properties, held));
    let value = match held {
        Some(held) => {
            let framework = cache::text(node, UIA_FrameworkIdPropertyId)?;
            let framework = framework.as_deref().unwrap_or_default();
            held::content(control_type, framework, properties, held)
        }
        None => None,
    };
    let control_type = crate::dates::control_type(control_type, properties.setting);
    Ok(RawElement {
        handle,
        identity: None,
        role: mapping::role_in_page(control_type, (aria.as_deref(), &name)),
        name,
        value,
        state,
        bounds: mapping::bounds(cache::rectangle(node)?),
        capabilities: mapping::capabilities(properties),
        children: Vec::new(),
    })
}
