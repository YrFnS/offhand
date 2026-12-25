//! The guard that releases every key and button the session holds down.

use super::hold::Down;
use crate::error::Error;
use crate::platform::{InputEvent, Platform};

/// Posts input events and remembers what is down. Dropping it releases
/// whatever is still down, newest first, so a platform error or a panic in
/// the middle of a line leaves nothing held.
pub(super) struct Held<'a> {
    platform: &'a mut dyn Platform,
    /// The release owed for each key or button still down, oldest first.
    owed: Vec<InputEvent>,
    /// What `hold` lines have down, which this presses and lets go of never.
    down: Down,
}

impl<'a> Held<'a> {
    pub fn new(platform: &'a mut dyn Platform, down: Down) -> Self {
        Self {
            platform,
            owed: Vec::new(),
            down,
        }
    }

    /// The platform, for a look between two events. What is down stays
    /// owed meanwhile.
    pub fn platform(&mut self) -> &mut dyn Platform {
        self.platform
    }

    /// Whether a mouse button is down.
    pub fn presses(&self) -> bool {
        let button = |owed: &InputEvent| matches!(owed, InputEvent::ButtonUp(_));
        self.owed.iter().any(button)
    }

    pub fn post(&mut self, event: &InputEvent) -> Result<(), Error> {
        if self.down.has(event) {
            return Ok(());
        }
        // Owed before the press is posted: a press that fails or panics
        // half-made is released too. A spare release is harmless, a stuck
        // key is not.
        match event {
            InputEvent::KeyDown(key) => self.owed.push(InputEvent::KeyUp(*key)),
            InputEvent::ButtonDown(button) => self.owed.push(InputEvent::ButtonUp(*button)),
            InputEvent::KeyUp(_)
            | InputEvent::ButtonUp(_)
            | InputEvent::PointerMove { .. }
            | InputEvent::Wheel { .. }
            | InputEvent::Text(_) => {}
        }
        self.platform.input(event)?;
        // A release that went through is no longer owed; one that failed
        // stays owed and is tried once more on drop.
        if let Some(paid) = self.owed.iter().rposition(|owed| owed == event) {
            self.owed.remove(paid);
        }
        Ok(())
    }

    /// Leaves down what is down now, for the `release` line or the end of the
    /// batch.
    pub fn stays(&mut self) {
        self.down.owe(std::mem::take(&mut self.owed));
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        while let Some(release) = self.owed.pop() {
            // Nothing more can be done about a release the OS refuses, and
            // the releases after it must still be tried.
            let _ = self.platform.input(&release);
        }
    }
}
