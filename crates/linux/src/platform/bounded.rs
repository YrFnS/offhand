//! The way to a window's app over the accessibility bus, and how long one
//! call of the platform may wait for the X server or for that bus in all. Each single wait has the request limit
//! (`limits.request_millis`), and a call takes many: a server or an app that
//! answers each of them late would hold a command for minutes.
//!
//! - Connecting to the X server, or to a bus, ends within the request limit.
//! - So does each look at the X server: the list of windows, a picture, what
//!   is at a point. The change of a window has the time for the change
//!   besides.
//! - The read of a window over the accessibility bus, and what is done to an
//!   element there, end within `READS` request limits: a window of 12,036
//!   elements took 1.36 s, and one read takes up to 50,000.
//!
//! What posts input has the limit of each wait alone, since a long text
//! takes as long as it takes to type.

use offhand_core::error::Error;
use offhand_core::platform::WindowHandle;

use super::{LinuxPlatform, gone};
use crate::a11y_bus::{self, Named};
use crate::atspi::Node;
use crate::bus::Bus;
use crate::frame::{self, Shown};
use crate::over::Within;
use crate::window_list;

/// How many request limits the read of one window may take.
const READS: u32 = 10;

impl LinuxPlatform {
    /// Gives a look at the X server the request limit in all, for as long
    /// as what it returns lives.
    pub(super) fn looks(&self) -> Within {
        self.desktop.within(self.request)
    }

    /// A connection to the accessibility bus for one call of the platform.
    pub(crate) fn bus(&self) -> Result<Bus, Error> {
        let named = match &self.own {
            Some(own) => own.buses(&self.desktop),
            None => Named::read(Some(&self.desktop)),
        };
        let (bus, _) = a11y_bus::open(&named, self.request)?;
        bus.lasts(self.request * READS);
        Ok(bus)
    }
    /// A connection to the accessibility bus, and the frame of its app that
    /// is `window`, which is admitted first. The connection says when what
    /// is in that frame is read with no place (`Bus::placeless`).
    pub(crate) fn frame_of(&self, window: WindowHandle) -> Result<(Bus, Node), Error> {
        let _within = self.looks();
        self.admit(window)?;
        let handle = window.0;
        let id = u32::try_from(handle).map_err(|_| gone(handle))?;
        let read = window_list::read(&self.desktop, id)?;
        let (shown, maker) = read.ok_or_else(|| gone(handle))?;
        let process = maker.pid.ok_or_else(|| gone(handle))?;
        let shown = Shown {
            alone: false,
            title: shown.title,
            inner: shown.bounds,
            outer: window_list::framed(&self.desktop, id, shown.bounds)?,
        };
        let mut bus = self.bus()?;
        let alone = || window_list::sole(&self.desktop, id, process, &shown.title);
        let frame = frame::find(&mut bus, process, &shown, alone)?;
        Ok((bus, frame))
    }
}
