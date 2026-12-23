//! The two answers about a screen point: which window shows there
//! (`point_shows`) and which element of a window is there
//! (`point_element`). Both only look.

use std::cell::RefCell;

use offhand_core::error::Error;
use offhand_core::platform::{ElementHandle, RawElement, WindowHandle};

use super::{LinuxPlatform, gone};
use crate::atspi::{self, Node};
use crate::point_element::{answer, holds};
use crate::{point_shows, tree, window_list};

impl LinuxPlatform {
    /// Whether `window` is the top-level window the X server has on top at
    /// the point: `point_shows` says what counts as being on top.
    pub(super) fn shows(&self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.admit(window)?;
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        point_shows::shows(&self.desktop, id, x, y)
    }

    /// What `Platform::popup_at` answers. A list that `owned` names is a
    /// window of its own, and what it covers is not to be clicked.
    pub(super) fn popup(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.admit(window)?;
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        let Some(popup) = point_shows::popup(&self.desktop, id, x, y)? else {
            return Ok(false);
        };
        let lists = self.drop_downs(id)?;
        Ok(!lists.iter().any(|open| open.list.0 == u64::from(popup)))
    }

    /// The element of `window` at the point, from its app, or None: where
    /// another window is on top, nothing is asked of any app; where the
    /// point is outside what the app draws in (the window manager's title
    /// bar and frame), or the app names nothing deeper than its frame, or
    /// what it names is not at the point, there is none (`point_element`).
    pub(super) fn element_under(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        if !self.shows(window, x, y)? {
            return Ok(None);
        }
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        let drawn = window_list::read(&self.desktop, id)?.ok_or_else(|| gone(window.0))?;
        if !holds(Some(drawn.0.bounds), x, y) {
            return Ok(None);
        }
        let (bus, frame) = self.frame_of(window)?;
        // One call at a time, never two at once: the walk and the read take turns.
        let bus = RefCell::new(bus);
        let mut step = |node: &Node| -> Result<Option<(Node, Option<Node>)>, Error> {
            let call = atspi::at_point(&mut bus.borrow_mut(), node, x, y)?;
            let said = bus.borrow_mut().answers(&[call])?;
            let Some(child) = said.first().and_then(|said| atspi::object(said, false)) else {
                return Ok(None);
            };
            let call = atspi::parent(&mut bus.borrow_mut(), &child)?;
            let said = bus.borrow_mut().answers(&[call])?;
            let parent = said.first().and_then(|said| atspi::object(said, true));
            Ok(Some((child, parent)))
        };
        // No element's handle is acted through: core never does.
        let read = |line| tree::read_chain(&mut bus.borrow_mut(), line, ElementHandle(0));
        answer(&frame, (x, y), self.request, &mut step, read)
    }
}
