//! The `[marks]` settings.

use serde::Deserialize;

use super::Corner;
use crate::error::{Error, ErrorCode};

/// The most `before_millis` may be: each line that acts waits as long.
const BEFORE_MILLIS_MOST: u32 = 5000;

/// What offhand draws over the person's desktop while a session works there.
/// Every click goes through it to what is under it, and no picture that
/// offhand takes holds it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Marks {
    /// Whether the element that a line is about to act on gets a frame, where
    /// it shows.
    pub next_action: bool,
    /// How long the frame stands before the line runs, in milliseconds. At
    /// most `BEFORE_MILLIS_MOST`.
    pub before_millis: u32,
    /// Whether a bar says what the session does now, and which key stops it.
    pub state: bool,
    /// The corner of the person's main display the bar is in.
    pub corner: Corner,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            next_action: false,
            before_millis: 400,
            state: false,
            corner: Corner::TopRight,
        }
    }
}

impl Marks {
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.before_millis > BEFORE_MILLIS_MOST {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!("marks.before_millis must be at most {BEFORE_MILLIS_MOST}"),
            ));
        }
        Ok(())
    }
}
