//! The presses of the watched key that nobody has asked about yet, for the
//! thread of a platform that notes them (`Platform::presses`).
//!
//! It holds `KEPT` of them and drops none silently. When one more arrives,
//! those it holds are handed to `ReadPresses`, which core gives it: they are
//! read then and there as core reads them at any other look. So a session
//! nobody calls for days loses no stop and takes no more memory. Which
//! presses make a stop, and which were offhand's own, is for core to say:
//! by the moments alone the watch could not tell what it may let go.
//!
//! Without a reader a press that does not fit breaks the watch for good, as
//! does a look at the key that failed: the presses that stop a session may
//! be among those it could not hold or did not see.

use std::sync::Arc;
use std::time::Instant;

use crate::error::{Error, ErrorCode};

/// Reads presses of the watched key, oldest first, that nobody asked for.
/// It is called on the thread of the watch.
pub type ReadPresses = Arc<dyn Fn(Vec<Instant>) + Send + Sync>;

/// The most unread presses held.
pub const KEPT: usize = 256;

#[derive(Default)]
pub struct Unread {
    /// Oldest first, `KEPT` at most.
    presses: Vec<Instant>,
    /// None until core has given one.
    reader: Option<ReadPresses>,
    /// Why the watch reports nothing more. Set once, and never cleared.
    broken: Option<String>,
}

impl Unread {
    /// Adds a press, the latest so far. False once the watch is broken.
    pub fn keep(&mut self, press: Instant) -> bool {
        if self.presses.len() >= KEPT {
            match &self.reader {
                Some(read) => read(std::mem::take(&mut self.presses)),
                None => self.end(format!(
                    "more presses of the watched key went unread than the {KEPT} offhand keeps"
                )),
            }
        }
        if self.broken.is_none() {
            self.presses.push(press);
        }
        self.broken.is_none()
    }

    /// From now on `reader` reads the presses there is no room for.
    pub fn read_by(&mut self, reader: &ReadPresses) {
        self.reader = Some(reader.clone());
    }

    /// Breaks the watch for good, because of `why`. The first reason
    /// stays.
    pub fn end(&mut self, why: String) {
        self.broken.get_or_insert(why);
    }

    /// The presses that nobody read so far, oldest first. `io`, on this
    /// call and every later one, once the watch is broken.
    pub fn take(&mut self) -> Result<Vec<Instant>, Error> {
        if let Some(why) = &self.broken {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "{why}, so offhand can no longer say what the person pressed; only \
                     restarting it continues"
                ),
            ));
        }
        Ok(std::mem::take(&mut self.presses))
    }
}
