//! What `offhand doctor` and the tests ask of UI Automation itself, and of no
//! window.

use offhand_core::error::{Error, ErrorCode};

use super::WindowsPlatform;

impl WindowsPlatform {
    /// Asks UI Automation for the desktop's root element, the one above
    /// every window, and for nothing of it: no child and no name. An error
    /// carries Windows' own words. `offhand doctor` reports the answer.
    pub fn desktop_answers(&self) -> Result<(), Error> {
        let asked = self.reader.desktop();
        asked.map_err(|error| Error::new(ErrorCode::Io, error.message()))
    }

    /// True when UI Automation's `AutoSetFocus` setting was turned off and
    /// reads back as off, so that acting on a window behind the one in
    /// front leaves it behind.
    pub fn acts_behind(&self) -> bool {
        self.reader.auto_set_focus_off()
    }
}
