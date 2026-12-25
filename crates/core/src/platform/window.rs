//! An open window as a platform lists it.

use crate::actions::WindowChange;
use crate::perception::Bounds;

/// A platform's own name for one window. Core never looks inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowHandle(pub u64);

/// One open top-level window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub handle: WindowHandle,
    /// The name of the app that owns the window.
    pub app: String,
    pub title: String,
    pub bounds: Bounds,
    /// True for the window that receives keyboard input.
    pub focused: bool,
}

/// Whether a window is folded away, fills its display, or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Minimized,
    Maximized,
}

/// One window as the OS has it at one moment (see `Platform::window`).
///
/// `Move` and `Resize` are asked only of a window that is neither minimized
/// nor maximized, and `Front` only of one that is not minimized: any other is
/// answered as it is, with nothing asked. `Move`, `Resize`, `Minimize` and
/// `Restore` leave the pointer, the keyboard focus and the window in front as
/// they are, but that a window in front that is minimized hands the front on,
/// as it does for the person. Where `Platform::restore_takes_front` says that
/// a minimized window comes back in front, the platform may refuse the
/// `Restore` of one, which core does not ask for on the person's desktop, and
/// `Front` is asked of a minimized window too and brings it back. `Maximize`
/// may bring the window forward where the OS does, so on the person's desktop
/// core asks for it only of a window in front. `Front` takes the front and the
/// keyboard, so core asks for it in drive mode only. On the agent's own
/// desktop nothing is in front, and a platform made for it answers `Front`
/// with `unsupported`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub state: WindowState,
    /// Its rectangle, as `Window::bounds` gives it. That of a minimized
    /// window is no place on a display.
    pub bounds: Bounds,
    /// True for the window in front, the one that takes the keyboard.
    pub front: bool,
}

impl Placed {
    /// Whether the window reads as `change` asks: in front, at the place,
    /// of the size, or in the state it names. A window that is minimized
    /// or maximized is at no place and of no size a line asked for.
    pub fn shows(&self, change: WindowChange) -> bool {
        let Bounds {
            x,
            y,
            width,
            height,
        } = self.bounds;
        let normal = self.state == WindowState::Normal;
        match change {
            WindowChange::Front => self.front,
            WindowChange::Move { x: to_x, y: to_y } => normal && (x, y) == (to_x, to_y),
            WindowChange::Resize {
                width: wide,
                height: high,
            } => normal && (width, height) == (wide, high),
            WindowChange::Minimize => self.state == WindowState::Minimized,
            WindowChange::Maximize => self.state == WindowState::Maximized,
            WindowChange::Restore => normal,
        }
    }
}
