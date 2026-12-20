//! The two answers about a screen point: which window shows there
//! (`point_shows`) and which element of a window is there
//! (`point_element`). Both only look.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementHandle, RawElement, WindowHandle};

use super::{LinuxPlatform, gone};
use crate::atspi::{self, Node};
use crate::point_element::{descend, holds};
use crate::{point_shows, tree, window_list};

impl LinuxPlatform {
    /// Whether `window` is the top-level window the X server has on top at
    /// the point: `point_shows` says what counts as being on top.
    pub(super) fn shows(&self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.admit(window)?;
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        point_shows::shows(&self.desktop, id, x, y)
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
        let (mut bus, frame) = self.frame_of(window)?;
        let mut step = |node: &Node| -> Result<Option<(Node, Option<Node>)>, Error> {
            let call = atspi::at_point(&mut bus, node, x, y)?;
            let said = bus.answers(&[call])?;
            let Some(child) = said.first().and_then(|said| atspi::object(said, false)) else {
                return Ok(None);
            };
            let call = atspi::parent(&mut bus, &child)?;
            let said = bus.answers(&[call])?;
            let parent = said.first().and_then(|said| atspi::object(said, true));
            Ok(Some((child, parent)))
        };
        let Some(line) = descend(&frame, &mut step)? else {
            return Ok(None);
        };
        // No element's handle is acted through: core never does.
        match tree::read_chain(&mut bus, line, ElementHandle(0)) {
            Ok((element, places)) if places.iter().all(|place| holds(*place, x, y)) => {
                Ok(Some(element))
            }
            Ok(_) => Ok(None),
            Err(error) if error.code == ErrorCode::StaleRef => Ok(None),
            Err(error) => Err(error),
        }
    }
}
