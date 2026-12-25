//! A web page that its browser has not put in the window's tree yet.
//!
//! A browser engine builds the elements of a page only once something
//! asks for them. The first read of its window is what asks, so that read
//! holds the browser's own frame and no document at all. Seen on Edge 159:
//! the document was there, whole, 10 ms after the first read for a page of
//! up to 1000 elements, 120 ms after it for 3000 and a second after it for
//! 10 000. A page with nothing on it is a document with no children, so an
//! empty page is not a missing one.
//!
//! `TreeReader::read` reads such a window again. Which window that is, is
//! told from what UI Automation reports of its elements, never from the
//! name of an app or the title of a window. Chrome and Firefox did the same
//! on their first read, and had the page in the second, 50 ms after it
//! (`tests/own_other_browsers.rs`). Firefox's window to choose a profile holds
//! no page at all: one read of it took 18 to 47 ms, the six of a snapshot 300.
//!
//! Firefox lists the pages of the tabs behind too, and the one it keeps ready
//! for a new tab, each with the place that the page in front has. Only that
//! they are off screen tells them apart (`leave_out_behind`).

use std::time::Duration;

use offhand_core::config::Web;
use offhand_core::platform::RawElement;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
    UIA_FrameworkIdPropertyId, UIA_IsOffscreenPropertyId,
};
use windows::core::Result;

use crate::cache;
use crate::mapping::{CHROMIUM, GECKO};

/// The `FrameworkId` a browser engine gives every element it reports, of
/// its own frame and of a page alike: Chromium, which Chrome, Edge and the
/// apps built on it share, and Firefox.
const ENGINES: [&str; 2] = [CHROMIUM, GECKO];

/// How a window is read while its page is missing: the settings
/// `web.page_reads` and `web.page_pause_millis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageReads {
    /// The most reads of one snapshot. Below 2 a window is read once.
    pub reads: u32,
    /// The wait before each read after the first.
    pub pause: Duration,
}

impl From<&Web> for PageReads {
    fn from(web: &Web) -> Self {
        Self {
            reads: web.page_reads,
            pause: Duration::from_millis(web.page_pause_millis.into()),
        }
    }
}

/// What the elements of one read show of a web page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Page {
    /// An element of a browser engine was among them.
    engine: bool,
    /// A document of a browser engine was among them.
    document: bool,
}

impl Page {
    /// Takes in one element, by its control type and its `FrameworkId`.
    pub(crate) fn see(&mut self, control_type: UIA_CONTROLTYPE_ID, framework: &str) {
        let engine = ENGINES.contains(&framework);
        self.engine |= engine;
        self.document |= engine && control_type == UIA_DocumentControlTypeId;
    }

    /// True when a browser engine made part of the tree and no document is
    /// in it: the page is still to come. A window no engine has a part in
    /// is never missing one.
    pub(crate) fn missing(self) -> bool {
        self.engine && !self.document
    }
}

/// What `node` and the elements below it show of a web page, from their
/// cache, which holds `TREE_PROPERTIES`: no request to the window's app.
pub(crate) fn seen(node: &IUIAutomationElement) -> Result<Page> {
    let mut page = Page::default();
    look(node, &mut page)?;
    Ok(page)
}

/// Stops at the first document: nothing after it changes the answer.
fn look(node: &IUIAutomationElement, page: &mut Page) -> Result<()> {
    let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
    let framework = cache::text(node, UIA_FrameworkIdPropertyId)?;
    page.see(control_type, framework.as_deref().unwrap_or_default());
    for child in cache::children(node)? {
        if page.document {
            break;
        }
        look(&child, page)?;
    }
    Ok(())
}

/// Takes the pages of the tabs behind out of `root`, which was made of `tree`:
/// a click at the place of one goes to the page in front, and the person sees
/// none of them. Only Firefox lists any.
pub(super) fn leave_out_behind(tree: &IUIAutomationElement, root: &mut RawElement) -> Result<()> {
    if cache::text(tree, UIA_FrameworkIdPropertyId)?.as_deref() != Some(GECKO) {
        return Ok(());
    }
    let mut pages = Vec::new();
    topmost(tree, &mut pages)?;
    let behind = behind(&pages);
    if !behind.is_empty() {
        without(root, &behind);
    }
    Ok(())
}

/// Puts the documents below `node` that no other is above into `pages`, each
/// with whether it is off screen.
fn topmost(node: &IUIAutomationElement, pages: &mut Vec<(Option<u64>, bool)>) -> Result<()> {
    for child in cache::children(node)? {
        if cache::number(&child, UIA_ControlTypePropertyId)? != UIA_DocumentControlTypeId.0 {
            topmost(&child, pages)?;
            continue;
        }
        let id = cache::runtime_id(&child)?;
        let id = id.as_ref().map(RawElement::identity_of);
        pages.push((id, cache::flag(&child, UIA_IsOffscreenPropertyId)?));
    }
    Ok(())
}

/// Which of `pages`, each with whether it is off screen, are behind one that
/// shows. None while none shows, as can be for a minimized window: nothing
/// then tells which is the one in front.
pub(super) fn behind(pages: &[(Option<u64>, bool)]) -> Vec<u64> {
    if pages.iter().all(|(_, off)| *off) {
        return Vec::new();
    }
    let off = pages.iter().filter(|(_, off)| *off);
    off.filter_map(|(id, _)| *id).collect()
}

/// Takes the elements `which` names out from below `root`, with all below
/// them.
pub(super) fn without(root: &mut RawElement, which: &[u64]) {
    let named = |element: &RawElement| element.identity.is_some_and(|id| which.contains(&id));
    root.children.retain(|child| !named(child));
    for child in &mut root.children {
        without(child, which);
    }
}
