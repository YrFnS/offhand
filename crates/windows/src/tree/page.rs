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
//! name of an app or the title of a window.

use std::time::Duration;

use offhand_core::config::Web;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
    UIA_FrameworkIdPropertyId,
};
use windows::core::Result;

use crate::cache;

/// The `FrameworkId` a browser engine gives every element it reports, of
/// its own frame and of a page alike: Chromium, which Chrome, Edge and the
/// apps built on it share (read from Edge 159), and Firefox (read from its
/// source, not from a run).
const ENGINES: [&str; 2] = ["Chrome", "Gecko"];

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
