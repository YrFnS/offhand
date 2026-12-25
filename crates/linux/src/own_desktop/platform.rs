//! What the platform does otherwise on the agent's own desktop.

use std::time::Duration;

use offhand_core::actions::WindowChange;
use offhand_core::config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Placed, WindowState};
use x11rb::protocol::xproto::Window as Id;

use super::OwnDesktop;
use crate::platform::LinuxPlatform;
use crate::x11::Desktop;
use crate::xdg::Places;
use crate::{window_control, xwayland};

impl LinuxPlatform {
    /// A platform whose windows are those of a desktop of its own, which it
    /// makes here and ends when it is dropped: `windows` lists that desktop,
    /// `open` starts an app there, and every app started there ends with it.
    /// `request` is as for `new`. `unsupported` where a program it needs is
    /// not installed, with its name (`server::find`).
    pub fn on_own_desktop(request: Duration, own: &config::OwnDesktop) -> Result<Self, Error> {
        let size = (own.screen_width, own.screen_height);
        let (own, desktop) = OwnDesktop::make(&Places::from_env(), size, request)?;
        let mut platform = Self::of(desktop, request);
        platform.own = Some(own);
        Ok(platform)
    }

    /// What `Platform::show_to_person` does.
    pub(crate) fn show_own(&mut self, watch: &config::Watch) -> Result<(), Error> {
        let limit = self.request;
        let Some(own) = &mut self.own else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "this session works on the person's desktop, which they see already",
            ));
        };
        own.show(watch, limit)
    }

    /// Fails where the X server of the person's desktop is one on which their
    /// keyboard and mouse cannot be watched (`xwayland`): the one this works
    /// on, or the one beside the agent's own.
    pub(crate) fn persons_server(&self) -> Result<(), Error> {
        if self.own.is_none() {
            return xwayland::refuse(&self.desktop);
        }
        xwayland::refuse(&Desktop::open(self.request)?)
    }

    /// `unsupported` for input to the whole desktop on the agent's own, as on
    /// every system: drive mode is for the person's.
    pub(crate) fn takes_input(&self) -> Result<(), Error> {
        if self.own.is_none() {
            return Ok(());
        }
        Err(Error::new(
            ErrorCode::Unsupported,
            "mouse and keyboard input reaches the person's desktop only, and this session works on \
             the agent's own",
        ))
    }

    /// `window_control::arrange` on the agent's own desktop, where no window
    /// is said to be in front. Bringing a minimized one back there takes the
    /// front from nobody, so it is asked.
    pub(crate) fn arrange_own(&self, id: Id, to: Option<WindowChange>) -> Result<Placed, Error> {
        if to == Some(WindowChange::Front) {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "on the agent's own desktop no window is in front, so none is brought there",
            ));
        }
        let arrange = |to| window_control::arrange(&self.desktop, id, to, self.request);
        let to = match to {
            Some(WindowChange::Restore) if arrange(None)?.state == WindowState::Minimized => {
                Some(WindowChange::Front)
            }
            to => to,
        };
        let placed = arrange(to)?;
        Ok(Placed {
            front: false,
            ..placed
        })
    }
}
