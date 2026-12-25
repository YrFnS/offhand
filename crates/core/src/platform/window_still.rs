//! When a window that was asked to change, and does not read as asked, has
//! stopped changing: an app may hold its window to a size, or take no
//! change at all, and the answer need not wait for the whole request time
//! to say so.

use std::time::{Duration, Instant};

use super::Placed;

/// How long a window that took a part of a change must read the same. The
/// app has answered by then, and what is left is the way there: openbox was
/// seen to move a window every 16 ms.
pub(super) const TOOK_PART: Duration = Duration::from_millis(250);
/// How long a window that shows nothing of a change must read the same.
/// Longer, as an app that is busy takes the change late.
pub(super) const TOOK_NONE: Duration = Duration::from_secs(1);

/// The reads of one window since it was asked to change.
#[derive(Debug)]
pub struct Still {
    last: Placed,
    since: Instant,
    /// Whether any read differed from the one before it.
    changed: bool,
}

impl Still {
    /// `was` is how the window read before it was asked, `at` when it was.
    pub const fn new(was: Placed, at: Instant) -> Self {
        Self {
            last: was,
            since: at,
            changed: false,
        }
    }

    /// Whether the window, which reads as `now` at the moment `at`, has
    /// stopped changing: nothing more is to be waited for.
    pub fn stopped(&mut self, now: Placed, at: Instant) -> bool {
        if now != self.last {
            (self.last, self.since, self.changed) = (now, at, true);
        }
        let quiet = if self.changed { TOOK_PART } else { TOOK_NONE };
        at.saturating_duration_since(self.since) >= quiet
    }
}
