//! The trait each OS crate implements.

use super::action::ElementAction;
use super::input::InputEvent;
use super::tree::{ElementHandle, RawElement};
use super::window::{Window, WindowHandle};
use crate::error::Error;

/// One operating system, as core sees it: it reports facts and performs
/// acts, and decides nothing. Core checks the safety gate and the mode
/// before it calls `act` or `input`.
///
/// The trait has no `Send` or `Sync` bound: an OS accessibility object can
/// be tied to the thread that made it.
///
/// Every method fails with one of these codes:
/// - `stale_ref`: a handle no longer names a window or element;
/// - `unsupported`: the OS, or this element, cannot do what was asked;
/// - `permission_missing`: the OS has not granted accessibility or input;
/// - `io`: any other OS failure.
pub trait Platform {
    /// Every open top-level window.
    fn windows(&mut self) -> Result<Vec<Window>, Error>;

    /// The element tree of one window, with the window itself as the root.
    /// It ends the life of the handles from that window's earlier snapshot.
    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error>;

    /// Performs an accessibility action on one element. It leaves the
    /// pointer, the focused window and the clipboard as they were; when the
    /// OS cannot do the action without touching one of them, it fails with
    /// `unsupported` and does nothing.
    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error>;

    /// Posts one raw input event to the desktop.
    fn input(&mut self, event: &InputEvent) -> Result<(), Error>;
}
