//! The two answers about a screen point: which window shows there
//! (`point_shows`) and which element of a window is there
//! (`point_element`). Both only look.

use std::thread::sleep;

use offhand_core::error::Error;
use offhand_core::platform::{RawElement, WindowHandle};

use super::{LinuxPlatform, gone};
use crate::point_element::holds;
use crate::point_look::look;
use crate::x11::lost;
use crate::{point_shows, window_list};
use x11rb::protocol::xproto::ConnectionExt as _;

impl LinuxPlatform {
    /// Where the pointer is now, in root (screen) coordinates, read from
    /// the server at this moment; nothing is kept.
    pub(super) fn pointer_at(&self) -> Result<(i32, i32), Error> {
        let asked = self.desktop.conn().query_pointer(self.desktop.root);
        let at = asked.map_err(lost)?.reply().map_err(lost)?;
        Ok((i32::from(at.root_x), i32::from(at.root_y)))
    }

    /// Whether `window` is the top-level window the X server has on top at
    /// the point: `point_shows` says what counts as being on top.
    pub(crate) fn shows(&self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        let _within = self.looks();
        self.admit(window)?;
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        point_shows::shows(&self.desktop, id, x, y)
    }

    /// What `Platform::popup_at` answers. A list that `owned` names is a
    /// window of its own, and what it covers is not to be clicked.
    pub(crate) fn popup(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        let _within = self.looks();
        self.admit(window)?;
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        let Some(popup) = point_shows::popup(&self.desktop, id, x, y)? else {
            return Ok(false);
        };
        let lists = self.drop_downs(id)?;
        Ok(!lists.iter().any(|open| open.list.0 == u64::from(popup)))
    }

    /// The element of `window` at the point, from its app, and with `said` what
    /// is around it (`point_look`), or none: where
    /// another window is on top, nothing is asked of any app; where the
    /// point is outside what the app draws in (the window manager's title
    /// bar and frame), or the app names nothing deeper than its frame, or
    /// what it names is not at the point, there is none (`point_element`).
    /// So is there where the app gives its elements no place on the screen
    /// (`frame`): what it names at a screen point is not at that point.
    pub(crate) fn element_under(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
        said: bool,
    ) -> Result<Vec<RawElement>, Error> {
        if !self.shows(window, x, y)? {
            return Ok(Vec::new());
        }
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        let drawn = window_list::read(&self.desktop, id)?.ok_or_else(|| gone(window.0))?;
        if !holds(Some(drawn.0.bounds), x, y) {
            return Ok(Vec::new());
        }
        let (mut bus, frame) = self.frame_of(window)?;
        if bus.placeless {
            return Ok(Vec::new());
        }
        look(&mut bus, &frame, (x, y), self.request, said, sleep)
    }
}
