//! A window while the list of one of its combo boxes is open.
//!
//! That list is a window of its own on the desktop. For a combo box of
//! version 6 of the system's controls (visual styles) UI Automation puts it
//! among the parts of the combo box, and the window reads in one request.
//! For one of version 5, the combo box of user32, it does half of that:
//! the first part of the combo box is the list, but what is above the list
//! is the desktop, and what comes after it is each window behind it there,
//! the one with the combo box in it among them. A request for the whole
//! tree goes on into those, never comes back up to the combo box, and
//! fails with "Malformed Cacheresponse pTreeStructure String (missing
//! closing parens)", whatever it asks for and in either view. Asked for one
//! by one, the elements of such a window went round without an end. Seen on
//! Windows 11 on plain Win32 windows and on Windows Forms without visual
//! styles. A WPF window reads as before.
//!
//! So such a window is read in parts: each element from the window down to
//! the combo box by itself, what hangs beside them as a window of its own
//! is read, and the list by its handle. The other parts of the combo box
//! are asked for from the last one back, which ends at the list, so nothing
//! is asked of a window that is not the app's.

use std::time::{Duration, Instant};

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_Full, IUIAutomationCacheRequest, IUIAutomationElement, TreeScope,
    TreeScope_Children, TreeScope_Element, UIA_E_TIMEOUT, UIA_NativeWindowHandlePropertyId,
    UIA_RuntimeIdPropertyId,
};
use windows::core::{HRESULT, Result};

use super::columns::ToAsk;
use super::elements::element;
use super::{Kept, TreeReader, hung, left_out};
use crate::cache;
use crate::until_modal::timed_out;
use crate::{combo_list, window_list};

/// The longest a read in parts goes on asking, or as long as one request
/// about a whole window has when that is longer (`long`). It makes some
/// requests for each part, and each may take the whole of
/// `limits.request_millis`.
pub(super) const MOST: Duration = Duration::from_secs(10);

/// More parts than a combo box has beside its list, which are its text or
/// its field and its button: a walk that goes on is lost.
const PARTS: usize = 8;

/// The open lists that no request for a whole window comes back from.
#[derive(Default)]
pub(super) struct Open {
    /// Each combo box with its list.
    lists: Vec<(HWND, HWND)>,
    /// The runtime ids of those combo boxes and of all above them.
    above: Vec<Vec<i32>>,
}

/// One read in parts.
struct Parts<'a> {
    open: &'a Open,
    /// The first handle, and the windows to leave out (`element`).
    given: (u64, &'a [HWND]),
    live: Vec<Kept>,
    until: Instant,
}

/// A window handle as UI Automation reports it: it fits in 32 bits.
fn number(window: HWND) -> i32 {
    window.0 as usize as i32
}

impl TreeReader {
    /// `read`, for a window with such a list too. It waits for no web page
    /// then, and `moved` cannot tell of that window until it is read again.
    pub(crate) fn window(
        &mut self,
        hwnd: HWND,
        next_handle: &mut u64,
        skip: &[HWND],
        page: bool,
    ) -> Result<RawElement> {
        // Before the first request, which waits for a hung window's app.
        hung::awake(hwnd)?;
        let most = MOST.max(self.long);
        if let Some(open) = self.open_lists(hwnd)? {
            return self.in_parts(hwnd, &open, next_handle, skip, most);
        }
        let read = self.read(hwnd, next_handle, skip, page);
        // It fails too when a list opened while it ran.
        if read.is_err()
            && let Some(open) = self.open_lists(hwnd)?
        {
            return self.in_parts(hwnd, &open, next_handle, skip, most);
        }
        read
    }

    /// `window`, with those of its lists that are `open`. Once it has gone
    /// on for `most` it asks for no more, and fails.
    pub(super) fn in_parts(
        &mut self,
        hwnd: HWND,
        open: &Open,
        next_handle: &mut u64,
        skip: &[HWND],
        most: Duration,
    ) -> Result<RawElement> {
        let ends = |window| window == hwnd || !window_list::exists(window);
        self.handles.forget(ends);
        self.shown.retain(|(window, _)| !ends(*window));
        let mut parts = Parts {
            open,
            given: (*next_handle, skip),
            live: Vec::new(),
            until: Instant::now() + most,
        };
        let place = self.places(TreeScope_Element)?;
        // SAFETY: both are live COM objects; a handle that names no window
        // makes the call fail, not misbehave.
        let window = unsafe { self.automation.ElementFromHandleBuildCache(hwnd, &place) }?;
        let mut root = self.part(&window, &mut parts, (hwnd, false))?;
        let first = *next_handle;
        hung::leave_out(hwnd, &mut root, first, &mut parts.live);
        *next_handle += parts.live.len() as u64;
        self.handles.keep(hwnd, first, parts.live);
        Ok(root)
    }

    /// The open lists that `hwnd` cannot be read whole with; None for nearly
    /// every window, which Windows says with no request to an app. A list
    /// that closes meanwhile is none. Fails when the app does not answer:
    /// the read of its window would wait for it once more.
    pub(super) fn open_lists(&self, hwnd: HWND) -> Result<Option<Open>> {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let wait = unsafe { self.automation.TransactionTimeout() }?;
        let (mut lists, mut above) = (Vec::new(), Vec::new());
        for (combo, list) in combo_list::open(hwnd, Duration::from_millis(wait.into()))? {
            match self.lost(hwnd, combo, list) {
                Ok(Some(ids)) => {
                    lists.push((combo, list));
                    above.extend(ids);
                }
                Err(error) if timed_out(&error) => return Err(error),
                Ok(None) | Err(_) => {}
            }
        }
        Ok((!lists.is_empty()).then_some(Open { lists, above }))
    }

    /// The runtime ids from `combo` up to the window `hwnd`, when UI
    /// Automation does not lead from `list` back to `combo`. None when it
    /// does, and for a combo box of another window.
    fn lost(&self, hwnd: HWND, combo: HWND, list: HWND) -> Result<Option<Vec<Vec<i32>>>> {
        // SAFETY: `automation` is a live COM object; a handle that names no
        // window makes the call fail, not misbehave.
        let list = unsafe { self.automation.ElementFromHandle(list) }?;
        if (self.window_above(&list)?).is_some_and(|(_, above)| above == combo) {
            return Ok(None);
        }
        let place = self.places(TreeScope_Element)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let walker = unsafe { self.automation.ControlViewWalker() }?;
        let mut ids = Vec::new();
        // SAFETY: as for the list, and `place` is a live COM object.
        let mut node = unsafe { self.automation.ElementFromHandleBuildCache(combo, &place) }?;
        loop {
            ids.extend(cache::runtime_id(&node)?);
            if cache::number(&node, UIA_NativeWindowHandlePropertyId)? == number(hwnd) {
                return Ok(Some(ids));
            }
            // SAFETY: all three are live COM objects, which is all the call needs.
            let parent = unsafe { walker.GetParentElementBuildCache(&node, &place) };
            match cache::found(parent)? {
                Some(parent) => node = parent,
                None => return Ok(None),
            }
        }
    }

    /// `node`, which was read with `places`, and everything below it. `above`
    /// is the nearest window above it.
    fn part(
        &self,
        node: &IUIAutomationElement,
        parts: &mut Parts<'_>,
        (above, inside_password): (HWND, bool),
    ) -> Result<RawElement> {
        if Instant::now() >= parts.until {
            return Err(HRESULT(UIA_E_TIMEOUT as i32).into());
        }
        let id = cache::runtime_id(node)?;
        let own = cache::number(node, UIA_NativeWindowHandlePropertyId)?;
        let window = match own {
            0 => above,
            own => HWND(own as isize as *mut _),
        };
        let handle = ElementHandle(parts.given.0 + parts.live.len() as u64);
        // Before anything is asked for it, or for what is below it.
        if let Some(unread) = hung::unread(handle, (window, above)) {
            parts.live.push(Kept {
                element: node.clone(),
                password: inside_password,
                window,
                stands_in: false,
            });
            return Ok(unread);
        }
        if !id.is_some_and(|id| parts.open.above.contains(&id)) {
            // SAFETY: both are live COM objects, which is all the call needs.
            let read = || unsafe { node.BuildUpdatedCache(&self.tree_request) };
            let tree = self.for_long(above, read)?;
            let (given, live) = (parts.given, &mut parts.live);
            // Of what is in a password field there is nothing to ask.
            let mut ask = ToAsk::default();
            if inside_password {
                ask.in_password = true;
            } else {
                ask = self.to_ask(above, &tree, given.1)?;
            }
            let (mut holdings, joined) = self.holdings((above, node), &tree, &ask)?;
            let mut rows = self.columns(ask, &holdings)?;
            let held = (
                &mut holdings,
                joined.as_ref(),
                &mut rows,
                &self.without_id() as _,
            );
            return element(&tree, held, given, live, (inside_password, above));
        }
        let mut lists = parts.open.lists.iter();
        let below = match lists.find(|(combo, _)| number(*combo) == own) {
            Some((_, list)) => self.combo_parts(node, *list)?,
            None => {
                let scope = TreeScope(TreeScope_Element.0 | TreeScope_Children.0);
                let places = self.places(scope)?;
                // SAFETY: both are live COM objects, which is all the call needs.
                cache::children(&unsafe { node.BuildUpdatedCache(&places) }?)?
            }
        };
        let skip = parts.given.1;
        let now = self.refresh(node)?;
        let mut read = self.single(&now, handle, inside_password)?;
        let password = read.state.password;
        parts.live.push(Kept {
            element: now,
            password,
            window,
            stands_in: false,
        });
        for child in below.iter().filter(|child| !left_out(child, skip)) {
            read.children
                .push(self.part(child, parts, (window, password))?);
        }
        Ok(read)
    }

    /// The parts of `combo` in their order, of which `list` is the first.
    fn combo_parts(
        &self,
        combo: &IUIAutomationElement,
        list: HWND,
    ) -> Result<Vec<IUIAutomationElement>> {
        let place = self.places(TreeScope_Element)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let walker = unsafe { self.automation.ControlViewWalker() }?;
        let mut parts = Vec::new();
        // SAFETY: all three are live COM objects, which is all the call needs.
        let mut at = unsafe { walker.GetLastChildElementBuildCache(combo, &place) };
        while let Some(part) = cache::found(at)? {
            let window = cache::number(&part, UIA_NativeWindowHandlePropertyId)?;
            if window == number(list) || parts.len() == PARTS {
                break;
            }
            // SAFETY: all three are live COM objects, which is all the call needs.
            at = unsafe { walker.GetPreviousSiblingElementBuildCache(&part, &place) };
            parts.push(part);
        }
        // SAFETY: both are live COM objects; a handle that names no window
        // makes the call fail, not misbehave.
        parts.push(unsafe { self.automation.ElementFromHandleBuildCache(list, &place) }?);
        parts.reverse();
        Ok(parts)
    }

    /// A request, in the control view, for what tells elements apart.
    fn places(&self, scope: TreeScope) -> Result<IUIAutomationCacheRequest> {
        let told_by = [UIA_RuntimeIdPropertyId, UIA_NativeWindowHandlePropertyId];
        let place = cache::request(&self.automation, &told_by, AutomationElementMode_Full)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let control_view = unsafe { self.automation.ControlViewCondition() }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        unsafe { place.SetTreeFilter(&control_view) }?;
        // SAFETY: `place` is a live COM object, which is all the call needs.
        unsafe { place.SetTreeScope(scope) }?;
        Ok(place)
    }
}
