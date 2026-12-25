//! Pictures of the session's window for a caller that decides by itself when
//! one is due, as offhand's own loop does (`brain`): when the window has
//! little to read, and nothing in it that its text leaves out.

use super::batch::Session;
use super::own_desktop::no_window;
use crate::error::Error;
use crate::perception::Snapshot;
use crate::platform::{CaptureTarget, Captured, Platform};

impl Session {
    /// The current snapshot. None before the first and after a failed one.
    pub(crate) const fn was_shown(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()
    }

    /// Whether the current snapshot says too little of its window (see
    /// `Snapshot::says_too_little`) and a picture would show nothing that it
    /// keeps back (see `Snapshot::keeps_back`). False with no snapshot.
    pub(crate) fn little_to_read(&self, few_elements: usize) -> bool {
        let little = self.snapshot.as_ref();
        little.is_some_and(|now| now.says_too_little(few_elements) && !now.keeps_back())
    }

    /// The pixels of the session's window and of nothing else. The caller
    /// says with `pictured` that it showed them to somebody.
    pub(crate) fn capture(&mut self, platform: &mut dyn Platform) -> Result<Captured, Error> {
        let window = self.window.ok_or_else(no_window)?;
        platform.capture(CaptureTarget::Window(window))
    }

    /// Forgets what the picture last sent showed, so that no line names a
    /// pixel of it any more.
    pub(crate) const fn picture_is_past(&mut self) {
        self.picture = None;
    }
}
