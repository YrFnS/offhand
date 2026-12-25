//! Whether an X11 window is minimized, maximized or neither, from what its
//! window manager wrote on it.
//!
//! ICCCM's `WM_STATE` says `IconicState` of every window that is not
//! mapped: openbox marks a window on another workspace so, and one that is
//! rolled up into its title bar, and neither is minimized. EWMH has a word
//! of its own for that, `_NET_WM_STATE_HIDDEN`, and a window manager that
//! says that it uses it (`_NET_SUPPORTED`) is believed on it alone. Some
//! say it of a rolled-up window too. Of that one the frame still shows, as
//! that of a minimized window does not.

use offhand_core::platform::WindowState;
use x11rb::protocol::xproto::Atom;

use crate::window_request::{Atoms, ICONIC};

/// What a window manager wrote on a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Marks {
    /// `WM_STATE` holds `IconicState`.
    iconic: bool,
    /// `_NET_WM_STATE` holds `_NET_WM_STATE_HIDDEN`.
    hidden: bool,
    /// It holds both maximized atoms: one of them alone is neither.
    maximized: bool,
    /// It holds `_NET_WM_STATE_SHADED`: rolled up into its title bar.
    pub(crate) rolled: bool,
}

/// `Marks` from the first number of `WM_STATE` and the atoms of
/// `_NET_WM_STATE`.
pub(crate) fn marks(wm_state: Option<u32>, ewmh: &[Atom], atoms: &Atoms) -> Marks {
    let has = |atom: Atom| ewmh.contains(&atom);
    Marks {
        iconic: wm_state == Some(ICONIC),
        hidden: has(atoms._NET_WM_STATE_HIDDEN),
        maximized: has(atoms._NET_WM_STATE_MAXIMIZED_VERT)
            && has(atoms._NET_WM_STATE_MAXIMIZED_HORZ),
        rolled: has(atoms._NET_WM_STATE_SHADED),
    }
}

impl Marks {
    /// Whether the window is folded away, where the window manager says of
    /// itself that it `hides`, that is, that it uses the word for it.
    pub(crate) const fn folded(self, hides: bool) -> bool {
        if hides { self.hidden } else { self.iconic }
    }

    /// The window's state. `frame_shows` counts of one that is rolled up
    /// and may be folded away.
    pub(crate) const fn state(self, hides: bool, frame_shows: bool) -> WindowState {
        if self.folded(hides) && !(self.rolled && frame_shows) {
            WindowState::Minimized
        } else if self.maximized {
            WindowState::Maximized
        } else {
            WindowState::Normal
        }
    }
}
