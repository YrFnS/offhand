//! Reads one window's element tree through UI Automation, in three requests
//! however many elements the window has, and keeps the live element behind
//! each handle it gives out. `single` reads one element on its own, and
//! `held` says what an element holds. A browser's window whose page is not
//! in the tree yet is read again, one more request each time (see `page`).

use std::time::Duration;

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_Full, AutomationElementMode_None, CUIAutomation8, ExpandCollapseState,
    IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition, IUIAutomationElement,
    ToggleState, TreeScope_Subtree, UIA_BoundingRectanglePropertyId, UIA_CONTROLTYPE_ID,
    UIA_ControlTypePropertyId, UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_ExpandCollapsePatternId, UIA_FrameworkIdPropertyId, UIA_HasKeyboardFocusPropertyId,
    UIA_InvokePatternId, UIA_IsEnabledPropertyId, UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_IsInvokePatternAvailablePropertyId, UIA_IsKeyboardFocusablePropertyId,
    UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId, UIA_IsScrollPatternAvailablePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId, UIA_IsTextPatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
    UIA_NamePropertyId, UIA_NativeWindowHandlePropertyId, UIA_PATTERN_ID, UIA_PROPERTY_ID,
    UIA_RuntimeIdPropertyId, UIA_ScrollHorizontallyScrollablePropertyId, UIA_ScrollPatternId,
    UIA_ScrollVerticallyScrollablePropertyId, UIA_SelectionItemIsSelectedPropertyId,
    UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ToggleToggleStatePropertyId,
    UIA_ValueIsReadOnlyPropertyId, UIA_ValuePatternId,
};
use windows::core::Result;

use crate::cache::{self, request};
use crate::handles::Handles;
use crate::mapping::{self, Properties};
use crate::window_list;

mod held;
#[cfg(test)]
mod held_tests;
mod look;
#[cfg(test)]
mod look_tests;
mod open_list;
#[cfg(test)]
mod open_list_tests;
mod page;
#[cfg(test)]
mod page_tests;
mod single;
#[cfg(test)]
mod single_tests;

use held::{Held, Holdings};
pub(crate) use page::PageReads;

/// What the tree request fetches for every element. What an element holds
/// is absent on purpose: see `TreeReader::read`. `page` reads the framework
/// id, `left_out` the window an element is, and `look` whether it is off
/// screen.
const TREE_PROPERTIES: [UIA_PROPERTY_ID; 24] = [
    UIA_RuntimeIdPropertyId,
    UIA_NativeWindowHandlePropertyId,
    UIA_ControlTypePropertyId,
    UIA_FrameworkIdPropertyId,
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
    UIA_IsScrollPatternAvailablePropertyId,
    UIA_ScrollHorizontallyScrollablePropertyId,
    UIA_ScrollVerticallyScrollablePropertyId,
];

/// The patterns an action goes through. Fetching a pattern reads none of
/// its properties, so the Value pattern here asks for no value.
const ACTION_PATTERNS: [UIA_PATTERN_ID; 6] = [
    UIA_InvokePatternId,
    UIA_TogglePatternId,
    UIA_ExpandCollapsePatternId,
    UIA_SelectionItemPatternId,
    UIA_ValuePatternId,
    UIA_ScrollPatternId,
];

/// What is kept behind a handle.
struct Kept {
    /// The live element.
    element: IUIAutomationElement,
    /// The snapshot treated it as a password field, or as inside one.
    password: bool,
}

pub(crate) struct TreeReader {
    automation: IUIAutomation2,
    /// True when `automation` reports its `AutoSetFocus` setting off, which
    /// `new` asks for. `act::may_act` reads it.
    auto_set_focus_off: bool,
    /// Fetches a whole subtree of the control view with `TREE_PROPERTIES`.
    tree_request: IUIAutomationCacheRequest,
    /// Fetches `held::PROPERTIES` of one element.
    held_request: IUIAutomationCacheRequest,
    /// Fetches `held::PROPERTIES` of an element and of all below it that
    /// `may_hold` matches.
    holdings_request: IUIAutomationCacheRequest,
    /// Fetches `TREE_PROPERTIES` and `ACTION_PATTERNS` of one element.
    element_request: IUIAutomationCacheRequest,
    /// Matches an element that may hold something and is not a password
    /// field (`held::condition`).
    may_hold: IUIAutomationCondition,
    /// Fetches what is on screen of a window (`look::request`).
    shown_request: IUIAutomationCacheRequest,
    /// The elements of each window's latest snapshot.
    handles: Handles<HWND, Kept>,
    /// What each of those windows showed when it was last looked at.
    shown: Vec<(HWND, Vec<look::Shown>)>,
    /// How a window is read while its web page is missing.
    page_reads: PageReads,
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
        // While `AutoSetFocus` is on, UI Automation sets the focus to an
        // element before it calls one of the element's patterns, and that
        // brings the element's window to the front. A failure here is not
        // one of the reader: `act::may_act` then keeps to the window in front.
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let turned_off = unsafe { automation.SetAutoSetFocus(false) };
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let reported = unsafe { automation.AutoSetFocus() };
        let auto_set_focus_off = turned_off.is_ok() && reported.is_ok_and(|on| !on.as_bool());

        // The tree keeps each element's link to the live one, for acting.
        let tree_request = request(&automation, &TREE_PROPERTIES, AutomationElementMode_Full)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let control_view = unsafe { automation.ControlViewCondition() }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        unsafe { tree_request.SetTreeFilter(&control_view) }?;
        // SAFETY: `tree_request` is a live COM object, which is all the call needs.
        unsafe { tree_request.SetTreeScope(TreeScope_Subtree) }?;

        let element_request = request(&automation, &TREE_PROPERTIES, AutomationElementMode_Full)?;
        for pattern in ACTION_PATTERNS {
            // SAFETY: `element_request` is a live COM object, which is all the call needs.
            unsafe { element_request.AddPattern(pattern) }?;
        }

        let may_hold = held::condition(&automation)?;
        let holdings_request = request(&automation, &held::PROPERTIES, AutomationElementMode_None)?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let listed = unsafe { automation.CreateAndCondition(&control_view, &may_hold) }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        unsafe { holdings_request.SetTreeFilter(&listed) }?;
        // SAFETY: `holdings_request` is a live COM object, which is all the call needs.
        unsafe { holdings_request.SetTreeScope(TreeScope_Subtree) }?;

        Ok(Self {
            held_request: request(&automation, &held::PROPERTIES, AutomationElementMode_None)?,
            holdings_request,
            may_hold,
            shown_request: look::request(&automation, &control_view)?,
            automation,
            auto_set_focus_off,
            tree_request,
            element_request,
            handles: Handles::new(),
            shown: Vec::new(),
            page_reads: PageReads::from(&offhand_core::config::Web::default()),
        })
    }

    pub(crate) const fn set_page_reads(&mut self, page_reads: PageReads) {
        self.page_reads = page_reads;
    }

    /// Asks for the desktop's root element and lets it go: nothing of it
    /// is read.
    pub(crate) fn desktop(&self) -> Result<()> {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        unsafe { self.automation.GetRootElement() }.map(drop)
    }

    /// The tree of the window `hwnd`, each element under a handle taken from
    /// `next_handle`. The handles of the window's earlier snapshot end here,
    /// whether or not this one succeeds, and so do those of closed windows.
    ///
    /// What the elements hold (`held`) comes from a second request, whose
    /// tree has only the elements that may hold something and are not
    /// password fields, so a password's value is never asked for. The two
    /// answers are joined by runtime id.
    ///
    /// Each of `skip` is a window that `hwnd` owns and that is read on its
    /// own (`platform::owned`): UI Automation hands an owned window's
    /// elements out below its owner's too, and here they are left out.
    /// `page` is whether a web page is waited for, as `tree` does.
    pub(crate) fn read(
        &mut self,
        hwnd: HWND,
        next_handle: &mut u64,
        skip: &[HWND],
        page: bool,
    ) -> Result<RawElement> {
        let ends = |window| window == hwnd || !window_list::exists(window);
        self.handles.forget(ends);
        self.shown.retain(|(window, _)| !ends(*window));
        // SAFETY: `automation` is a live COM object; a handle that names no
        // window makes the call fail, not misbehave.
        let window = unsafe { self.automation.ElementFromHandle(hwnd) }?;
        let tree = self.tree(&window, page)?;
        let mut holdings = held::of_window(&window, &tree, &self.holdings_request)?;
        let shown = look::of_tree(&tree, &holdings, skip)?;
        self.shown.extend(shown.map(|shown| (hwnd, shown)));
        let first = *next_handle;
        let mut live = Vec::new();
        let root = element(&tree, &mut holdings, (first, skip), &mut live, false)?;
        *next_handle += live.len() as u64;
        self.handles.keep(hwnd, first, live);
        Ok(root)
    }

    /// The whole tree of `window`, in one request. With `page`, and while
    /// that tree is a browser's and holds none, it waits and asks again, up to
    /// `page_reads.reads` requests in all, and returns the last answer: a
    /// window that stays without a page is still read. A tree no browser
    /// engine made a part of costs one request and no wait.
    fn tree(&self, window: &IUIAutomationElement, page: bool) -> Result<IUIAutomationElement> {
        let mut reads = 1;
        // Nothing in this loop looks at the stop key, so the config bounds
        // its reads, and their pauses together to what one request may
        // take. With the defaults it ends after at most 18 250 ms: six
        // reads that each take the whole 3000 ms of `limits.request_millis`
        // and five pauses of 50 ms. The two other requests of `read` make
        // that 24 250 ms for one snapshot.
        loop {
            // SAFETY: both are live COM objects, which is all the call needs.
            let tree = unsafe { window.BuildUpdatedCache(&self.tree_request) }?;
            if !page || reads >= self.page_reads.reads || !page::seen(&tree)?.missing() {
                return Ok(tree);
            }
            reads += 1;
            std::thread::sleep(self.page_reads.pause);
        }
    }

    /// Whether UI Automation leaves the focus alone when a pattern is
    /// called: its `AutoSetFocus` setting is off.
    pub(crate) fn auto_set_focus_off(&self) -> bool {
        self.auto_set_focus_off
    }

    /// The window and the live element behind `handle`, or None when no
    /// window's latest snapshot gave that handle out.
    pub(crate) fn live(&self, handle: ElementHandle) -> Option<(HWND, &IUIAutomationElement)> {
        let (window, kept) = self.handles.find(handle.0)?;
        Some((window, &kept.element))
    }

    /// `element` as it is now, with `TREE_PROPERTIES` and `ACTION_PATTERNS`
    /// in its cache: one request to its app.
    pub(crate) fn refresh(&self, element: &IUIAutomationElement) -> Result<IUIAutomationElement> {
        // SAFETY: both are live COM objects, which is all the call needs.
        unsafe { element.BuildUpdatedCache(&self.element_request) }
    }
}

/// True when `node` is one of the windows `skip` names. An element that is
/// no window, or will not say, is none of them.
fn left_out(node: &IUIAutomationElement, skip: &[HWND]) -> bool {
    // Nothing is asked while no window is to be left out.
    let window = || cache::number(node, UIA_NativeWindowHandlePropertyId);
    // A window handle fits in 32 bits, which is how the OS reports it.
    let is = |window: i32| skip.iter().any(|skip| skip.0 as usize as i32 == window);
    !skip.is_empty() && window().is_ok_and(|window| window != 0 && is(window))
}

/// `node` and everything below it, parents numbered before children: an
/// element's handle is `first` plus its place in `live`, where it is kept.
/// A child that is one of the windows `skip` names is left out with all
/// below it. `inside_password` is true below a password field: whatever
/// sits inside one is treated as a password field too, so no part of it
/// keeps a value.
fn element(
    node: &IUIAutomationElement,
    holdings: &mut Holdings,
    (first, skip): (u64, &[HWND]),
    live: &mut Vec<Kept>,
    inside_password: bool,
) -> Result<RawElement> {
    let mut properties = properties(node)?;
    properties.password |= inside_password;
    let handle = ElementHandle(first + live.len() as u64);
    live.push(Kept {
        element: node.clone(),
        password: properties.password,
    });
    // The condition in `read` already left password fields out of
    // `holdings`; `alone` leaves out what is inside one.
    let id = cache::runtime_id(node)?;
    let identity = id.as_ref().map(RawElement::identity_of);
    let held = id.and_then(|id| holdings.remove(&id));
    let children = cache::children(node)?
        .iter()
        .filter(|child| !left_out(child, skip))
        .map(|child| element(child, holdings, (first, skip), live, properties.password))
        .collect::<Result<_>>()?;
    Ok(RawElement {
        identity,
        children,
        ..alone(node, &properties, handle, held)?
    })
}

/// `node` without its children. `properties` are its own, after the caller
/// has decided whether it counts as a password field. `held` is what the
/// query for it answered, and the element gets its value from that
/// (`held::content`): a snapshot and a read of one element both come
/// through here, so both read a value the same way.
fn alone(
    node: &IUIAutomationElement,
    properties: &Properties,
    handle: ElementHandle,
    held: Option<Held>,
) -> Result<RawElement> {
    let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
    let value = match held {
        Some(held) => {
            let framework = cache::text(node, UIA_FrameworkIdPropertyId)?;
            let framework = framework.as_deref().unwrap_or_default();
            held::content(control_type, framework, properties, held)
        }
        None => None,
    };
    Ok(RawElement {
        handle,
        identity: None,
        role: mapping::role(control_type),
        name: cache::text(node, UIA_NamePropertyId)?.unwrap_or_default(),
        value,
        state: mapping::state(properties),
        bounds: mapping::bounds(cache::rectangle(node)?),
        capabilities: mapping::capabilities(properties),
        children: Vec::new(),
    })
}

pub(crate) fn properties(node: &IUIAutomationElement) -> Result<Properties> {
    let flag = |property| cache::flag(node, property);
    let number = |property| cache::number(node, property);
    let value_read_only = flag(UIA_IsValuePatternAvailablePropertyId)?
        .then(|| flag(UIA_ValueIsReadOnlyPropertyId))
        .transpose()?;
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
        setting: mapping::setting(
            UIA_CONTROLTYPE_ID(number(UIA_ControlTypePropertyId)?),
            &cache::text(node, UIA_FrameworkIdPropertyId)?.unwrap_or_default(),
            value_read_only,
            flag(UIA_IsTextPatternAvailablePropertyId)?,
        ),
        scrollable: flag(UIA_IsScrollPatternAvailablePropertyId)?
            && (flag(UIA_ScrollHorizontallyScrollablePropertyId)?
                || flag(UIA_ScrollVerticallyScrollablePropertyId)?),
    })
}
