//! What a window shows on screen, read on its own and compared with the
//! read before: one request, whose answer leaves out what is off screen. It
//! gives out no handle and ends the life of none.
//!
//! A browser asks each element of a page for what a whole read fetches, and
//! nearly all of a long page is off screen. Read from Edge 159: 0.4 s for
//! what was on screen of a page of 6000 elements, and 0.9 s for the tree of
//! all of them, with a second request to come for what they hold.

use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition,
    IUIAutomationElement, TreeScope_Subtree, UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId,
};
use windows::core::Result;

use super::held::{self, Held, Holdings};
use super::joined::{self, Joined};
use super::{TREE_PROPERTIES, TreeReader, alone, left_out, properties};
use crate::cache;

/// The handle of an element that is only compared: it names none kept.
const UNKEPT: ElementHandle = ElementHandle(0);

/// One element on screen: its runtime id, so that another that reads the
/// same in its place is not taken for it, and what a snapshot lists of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shown(Option<Vec<i32>>, RawElement);

/// A request for the elements on screen of a window, with what a snapshot
/// lists of each and what it holds. Like `held::condition` it leaves out
/// password fields, so what one holds is never asked for.
pub(super) fn request(
    automation: &IUIAutomation2,
    control_view: &IUIAutomationCondition,
) -> Result<IUIAutomationCacheRequest> {
    let mut on_screen = control_view.clone();
    for property in [UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId] {
        // SAFETY: `automation` is a live COM object and the variant outlives the call.
        let is_not = unsafe { automation.CreatePropertyCondition(property, &false.into()) }?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        on_screen = unsafe { automation.CreateAndCondition(&on_screen, &is_not) }?;
    }
    let asked: Vec<_> = TREE_PROPERTIES
        .into_iter()
        .chain(held::PROPERTIES)
        .collect();
    let request = cache::request(automation, &asked, AutomationElementMode_None)?;
    // SAFETY: both are live COM objects, which is all the call needs.
    unsafe { request.SetTreeFilter(&on_screen) }?;
    // SAFETY: `request` is a live COM object, which is all the call needs.
    unsafe { request.SetTreeScope(TreeScope_Subtree) }?;
    Ok(request)
}

/// What `tree`, the whole tree of a window, shows on screen. `held` is
/// what its elements hold: by runtime id, and by their place for those
/// without one. None for a window that is not to be looked at:
/// one that is a password field itself, since the filter of `request`
/// leaves out elements below the one asked and never that one, and one
/// with a password field that has elements inside it.
pub(super) fn of_tree(
    tree: &IUIAutomationElement,
    held: (&Holdings, Option<&Joined>),
    skip: &[HWND],
) -> Result<Option<Vec<Shown>>> {
    let mut shown = Vec::new();
    if cache::flag(tree, UIA_IsPasswordPropertyId)? || holds_a_password(tree)? {
        return Ok(None);
    }
    gather(tree, Some(held), skip, &mut shown)?;
    Ok(Some(shown))
}

/// What an element on screen holds, which has the runtime id `id` or none.
/// A read gives what it `read`: the answer for that id, or for an element
/// without one what the answer's element at its place holds, where it is
/// that one (`joined`). A look has what each
/// holds in its `own` cache. The two have to agree for a window at rest: a
/// read once kept nothing of an element without an id, and the look after
/// it said that the window moved (issue 401).
pub(super) fn holds<L>(
    id: Option<&Vec<i32>>,
    read: Option<(&Holdings, Option<&Joined<L>>)>,
    own: impl FnOnce() -> Result<Held>,
) -> Result<Option<Held>> {
    let joined = |joined: &Joined<L>| joined.from.as_ref().map(|(held, _)| held.clone());
    Ok(match (read, id) {
        (Some((holdings, _)), Some(id)) => holdings.get(id).cloned(),
        (Some((_, by_place)), None) => by_place.and_then(joined),
        (None, _) => Some(own()?),
    })
}

/// Whether a password field of `node` has elements inside it. The OS marks
/// the field and not them, so a look would ask what they hold.
fn holds_a_password(node: &IUIAutomationElement) -> Result<bool> {
    let children = cache::children(node)?;
    if cache::flag(node, UIA_IsPasswordPropertyId)? && !children.is_empty() {
        return Ok(true);
    }
    for child in &children {
        if holds_a_password(child)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Puts `node` and the elements below it that are on screen and no
/// password field into `shown`, from their cache: no request to the
/// window's app. What each holds is what was `read` of it, or in its own
/// cache (`holds`). One that a read lists as the second answer's element
/// is that element here too (`joined::own`).
fn gather(
    node: &IUIAutomationElement,
    read: Option<(&Holdings, Option<&Joined>)>,
    skip: &[HWND],
    shown: &mut Vec<Shown>,
) -> Result<()> {
    let in_tree = cache::children(node)?;
    let joined = read.and_then(|(_, joined)| joined);
    let (node, _) = joined::own(node, joined);
    let is = |property| cache::flag(node, property);
    if !is(UIA_IsOffscreenPropertyId)? && !is(UIA_IsPasswordPropertyId)? {
        let id = cache::runtime_id(node)?;
        let held = holds(id.as_ref(), read, || held::read(node))?;
        let element = alone(node, &properties(node)?, UNKEPT, held)?;
        shown.push(Shown(id, element));
    }
    for (at, child) in in_tree.iter().enumerate() {
        let below = Joined::at(joined, at);
        if !left_out(joined::own(child, below).0, skip) {
            gather(
                child,
                read.map(|(holdings, _)| (holdings, below)),
                skip,
                shown,
            )?;
        }
    }
    Ok(())
}

impl TreeReader {
    /// Whether what is on screen of the window `hwnd` reads otherwise than
    /// when `read` or this call last read it, without what the windows in
    /// `skip` show. None when nothing of it was on screen then, when it was
    /// never read, and while it takes a read in parts (`open_list`).
    pub(crate) fn moved(&mut self, hwnd: HWND, skip: &[HWND]) -> Result<Option<bool>> {
        super::hung::all_awake(hwnd)?;
        if self.open_lists(hwnd)?.is_some() {
            return Ok(None);
        }
        let looked = |(window, before): &(HWND, Vec<_>)| *window == hwnd && !before.is_empty();
        let Some(at) = self.shown.iter().position(looked) else {
            return Ok(None);
        };
        // SAFETY: `automation` is a live COM object; a handle that names no
        // window makes the call fail, not misbehave.
        let window = unsafe { self.automation.ElementFromHandle(hwnd) }?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let read = || unsafe { window.BuildUpdatedCache(&self.shown_request) };
        let tree = self.for_long(hwnd, read)?;
        let mut now = Vec::new();
        gather(&tree, None, skip, &mut now)?;
        let before = &mut self.shown[at].1;
        let moved = now != *before;
        *before = now;
        Ok(Some(moved))
    }
}
