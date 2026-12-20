//! What the tests of the platform reach into it with.

use offhand_core::platform::{ElementHandle, WindowHandle};

use super::LinuxPlatform;
use crate::atspi::Node;

impl LinuxPlatform {
    /// What the X server does when it gives the id of a closed window to a
    /// new one, which no test can make it do: from here on the window that
    /// has `window`'s id is of another process than the one remembered, a
    /// later one with the same process id.
    pub(crate) fn hand_to_another(&mut self, window: WindowHandle) {
        let owner = self.listed.get_mut(&window.0);
        owner.expect("a window of the latest listing").started -= 1;
    }

    /// The object on the accessibility bus that `element` was given out
    /// for, so that a test can ask the app something of its own.
    pub(crate) fn node_of(&self, element: ElementHandle) -> Option<Node> {
        Some(self.handles.find(element.0)?.1.node.clone())
    }
}
