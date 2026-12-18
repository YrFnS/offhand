//! The `Platform` implementation for Linux on X11.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{
    Answer, App, Display, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window,
    WindowHandle,
};

use crate::listed::{Owner, Seen, Verdict, judge};
use crate::x11::Desktop;
use crate::{app_list, display_list, window_list};

/// One X11 desktop, asked through one connection to its server.
///
/// A window handle is the id the X server knows the window by, and the
/// server gives the id of a closed window to a new one. So `listed` keeps
/// the process behind each window of the latest listing, and a handle is
/// good only while that process is still behind the window (`admit`): a
/// handle that listing did not give out, or whose window is gone, names
/// nothing, whatever window has the id now.
pub struct LinuxPlatform {
    desktop: Desktop,
    listed: HashMap<u64, Owner>,
}

/// The error of a method that waits for a later version.
fn not_yet(what: &str) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!("offhand cannot {what} on Linux yet; it lists windows, apps and displays there"),
    )
}

impl LinuxPlatform {
    /// Connects to the X server `DISPLAY` names. Where none is named or
    /// none answers, the error says which (`NoDisplay`). `request` is the
    /// longest one wait for the server may take, now and in every later
    /// call; a server silent for longer is an `io` error.
    pub fn new(request: Duration) -> Result<Self, Error> {
        Ok(Self {
            desktop: Desktop::connect(request)?,
            listed: HashMap::new(),
        })
    }

    /// Fails unless `window` is still the window the latest listing gave
    /// its handle out for.
    fn admit(&self, window: WindowHandle) -> Result<(), Error> {
        let handle = window.0;
        // An X id is 32 bits wide: a larger number is no window's.
        let now = match u32::try_from(handle) {
            Ok(id) => window_list::seen(&self.desktop, id)?,
            Err(_) => Seen::Gone,
        };
        match judge(self.listed.get(&handle).copied(), now) {
            Verdict::Same => Ok(()),
            Verdict::Gone => Err(Error::new(
                ErrorCode::StaleRef,
                format!("no window has the handle {handle}; list the windows again"),
            )),
            Verdict::Unknown => Err(Error::new(
                ErrorCode::Io,
                format!(
                    "nothing says which process is behind the window {handle}, so nothing \
                     shows that it is still the window that was listed"
                ),
            )),
        }
    }
}

#[cfg(test)]
impl LinuxPlatform {
    /// What the X server does when it gives the id of a closed window to a
    /// new one, which no test can make it do: from here on the window that
    /// has `window`'s id is of another process than the one remembered, a
    /// later one with the same process id.
    pub(crate) fn hand_to_another(&mut self, window: WindowHandle) {
        let owner = self.listed.get_mut(&window.0);
        owner.expect("a window of the latest listing").started -= 1;
    }
}

impl Platform for LinuxPlatform {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        let made = window_list::made(&self.desktop)?;
        let owners = made
            .iter()
            .filter_map(|(window, maker)| match maker.seen() {
                Seen::Owned(owner) => Some((window.handle.0, owner)),
                // Nothing is remembered of such a window, so `admit` lets no
                // call through to it.
                Seen::Gone | Seen::Unknown => None,
            });
        self.listed = owners.collect();
        Ok(made.into_iter().map(|(window, _)| window).collect())
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.admit(window)?;
        Err(not_yet("read a window"))
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.admit(window)?;
        Err(not_yet("read a window"))
    }

    fn element(&mut self, _: ElementHandle) -> Result<RawElement, Error> {
        Err(not_yet("read an element"))
    }

    fn act(&mut self, _: ElementHandle, _: &ElementAction) -> Result<(), Error> {
        Err(not_yet("act on an element"))
    }

    fn input(&mut self, _: &InputEvent) -> Result<(), Error> {
        Err(not_yet("post mouse or keyboard input"))
    }

    fn confirm(&mut self, _: &str, _: Duration) -> Result<Answer, Error> {
        Err(not_yet("ask the person at the machine a question"))
    }

    fn presses(&mut self, _: Key) -> Result<Vec<Instant>, Error> {
        Err(not_yet("watch a key"))
    }

    fn apps(&mut self) -> Result<Vec<App>, Error> {
        let made = window_list::made(&self.desktop)?;
        let behind = made
            .iter()
            .map(|(window, maker)| (maker.pid, maker.started, window.app.as_str()));
        Ok(app_list::count(behind))
    }

    fn displays(&mut self) -> Result<Vec<Display>, Error> {
        display_list::list(&self.desktop)
    }
}
