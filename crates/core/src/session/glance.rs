//! One look at the window after a batch that acted, by the cheapest way that
//! shows what the batch added too.
//!
//! - A window that is printed whole is read whole, with the handles behind the
//!   caller's refs left as they were (`Platform::glance`): a few requests
//!   however many elements it has.
//! - Of a longer one the platform is asked whether what is on screen moved
//!   (`Snapshot::moved`), where it can say: one request. That leaves out
//!   password fields and what is printed from off screen, so the last look
//!   reads each printed element as well.
//! - A platform that can do neither has each printed element read again
//!   (`change::differs`), which misses an element that is new.

use super::change::differs;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Snapshot};
use crate::platform::{Platform, WindowHandle};

/// The looks after one batch, at one window.
pub(super) struct Looks<'a> {
    window: Option<WindowHandle>,
    /// What each look is compared with.
    listed: &'a Snapshot,
    /// The most elements that are printed (`limits.snapshot_elements`).
    most: usize,
    /// Whether `Platform::moved` said, since `listed` was read, that what is
    /// on screen moved. It compares with what it last saw, so from then on it
    /// says nothing of `listed`.
    pub strayed: bool,
    /// The latest look, where that was a read of the whole window.
    pub seen: Option<Snapshot>,
}

impl<'a> Looks<'a> {
    pub const fn at(
        window: Option<WindowHandle>,
        listed: &'a Snapshot,
        limits: &Limits,
        strayed: bool,
    ) -> Self {
        Self {
            window,
            listed,
            most: limits.snapshot_elements,
            strayed,
            seen: None,
        }
    }

    /// Whether the window shows something else than `listed`. `last` is the
    /// last look, after which nobody looks for what this one leaves out.
    pub fn look(&mut self, platform: &mut dyn Platform, last: bool) -> Result<bool, Error> {
        self.seen = None;
        if self.strayed {
            return Ok(true);
        }
        let Some(window) = self.window else {
            return differs(platform, self.listed, self.most);
        };
        let looked = self.whole_or_shown(platform, window, last);
        match looked {
            // The window is gone, or one it owns closed while it was read.
            Err(gone) if gone.code == ErrorCode::StaleRef => Ok(true),
            Ok(Some(changed)) => Ok(changed),
            Ok(None) => differs(platform, self.listed, self.most),
            Err(error) => Err(error),
        }
    }

    /// `look` by one of the two quick ways. None where neither can tell.
    fn whole_or_shown(
        &mut self,
        platform: &mut dyn Platform,
        window: WindowHandle,
        last: bool,
    ) -> Result<Option<bool>, Error> {
        if self.listed.printed(usize::MAX).len() > self.most {
            match self.listed.moved(platform, window)? {
                Some(true) => {
                    self.strayed = true;
                    return Ok(Some(true));
                }
                Some(false) if last => return Ok(None),
                Some(false) => return Ok(Some(false)),
                None => {}
            }
        }
        self.seen = Snapshot::glance(platform, window)?;
        let changed = |now| !prints_as(self.listed, now, self.most);
        Ok(self.seen.as_ref().map(changed))
    }
}

/// Whether two reads of a window print the same elements. An element that is
/// not printed can come or go and shift the numbers of the others, and a
/// caller sees nothing of that.
fn prints_as(listed: &Snapshot, now: &Snapshot, most: usize) -> bool {
    let (listed, now) = (listed.printed(most), now.printed(most));
    listed.len() == now.len() && listed.iter().zip(now).all(|(was, now)| reads_as(was, now))
}

/// Whether two elements read the same, but for their numbers. A row whose
/// columns only one of the two reads came to did not change by that.
fn reads_as(was: &Element, now: &Element) -> bool {
    let mut now = Element {
        id: was.id,
        depth: was.depth,
        ..now.clone()
    };
    if was.state.columns_unread || now.state.columns_unread {
        now.value.clone_from(&was.value);
        now.state.columns_unread = was.state.columns_unread;
    }
    now == *was
}
