//! The window once it has come to rest after a batch.
//!
//! What a batch did can show in parts: a pane opens and fills, a page
//! loads. A caller that shows its model the window next would show it
//! halfway, and the model would spend a reply on a `wait` line. So the
//! window is read, and read again after a quiet time, until two reads in a
//! row list the same, for a bounded time. The idea is Glide's
//! (`SettleTracker`); no code of it is here.

use std::time::Duration;

use super::batch::Session;
use super::own_desktop::no_window;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Snapshot;
use crate::platform::Platform;

/// The window as it came to rest: the session's current snapshot.
#[derive(Debug)]
pub struct Settled<'a> {
    /// The number of `snapshot`.
    pub number: u64,
    pub snapshot: &'a Snapshot,
    /// The snapshot that was current before, when the window reads
    /// otherwise now. None when it reads as that one lists it, whose number
    /// is then still the current one, and when there was none.
    pub before: Option<Snapshot>,
    /// Whether the window reads as the snapshot before it.
    pub same: bool,
}

impl Session {
    /// Reads the window once when it reads as the current snapshot lists
    /// it. Otherwise it reads it into a new one, when two reads
    /// `limits.settle_quiet_millis` apart are the same, or as it is after
    /// `limits.settle_most_millis`. It fails as `observe` does, and when
    /// the person stops the session meanwhile.
    ///
    /// It follows a batch and stands for no `observe` a caller asked for.
    /// The picture last sent stays the one a point is a pixel of. A window
    /// that reads as before keeps the snapshot's number, since every ref
    /// still names what it named, and the element the last `focus` line
    /// named on the agent's own desktop stays the one typed text goes to.
    /// In a window that changed, that element may be another one that looks
    /// the same, a row further down for one, so it is forgotten.
    pub fn settle(&mut self, platform: &mut dyn Platform) -> Result<Settled<'_>, Error> {
        let (before, number) = (self.snapshot.take(), self.number);
        let (picture, reshaped) = (self.picture.take(), self.reshaped);
        let typing = self.typing.take();
        let read = self.read_at_rest(platform, before.clone());
        let same = reads_as(before.as_ref(), self.snapshot.as_ref());
        // However often it was read, a caller is told of one snapshot.
        self.number = number + u64::from(read.is_ok() && !same);
        read?;
        (self.picture, self.reshaped) = (picture, reshaped);
        self.typing = typing.filter(|_| same);
        let snapshot = self.snapshot.as_ref().ok_or_else(no_window)?;
        Ok(Settled {
            number: self.number,
            snapshot,
            before: before.filter(|_| !same),
            same,
        })
    }

    /// Reads the window until a read lists what the one before it did,
    /// `last` to begin with. A read that fails is tried again as long as
    /// there is time: a window can be unreadable while one page takes
    /// another's place. One that is gone is gone.
    fn read_at_rest(
        &mut self,
        platform: &mut dyn Platform,
        mut last: Option<Snapshot>,
    ) -> Result<(), Error> {
        let quiet = millis(self.limits.settle_quiet_millis);
        let most = millis((self.limits.settle_most_millis).min(self.limits.wait_millis));
        let started = self.now();
        loop {
            let read = self.observe(platform).map(|_| ());
            let gone = |error: &Error| error.code == ErrorCode::StaleRef;
            if quiet.is_zero() || self.stopped() || read.as_ref().is_err_and(gone) {
                return read;
            }
            if read.is_ok() && reads_as(last.as_ref(), self.snapshot.as_ref()) {
                return read;
            }
            let left = most.saturating_sub(self.now().saturating_sub(started));
            if left.is_zero() {
                return read;
            }
            last = self.snapshot.take();
            self.rest(platform, quiet.min(left))?;
        }
    }

    /// Sleeps `time` as a `wait` line does: the person's stop ends it. A
    /// dry run watches no key, so there it only sleeps.
    pub fn rest(&mut self, platform: &mut dyn Platform, time: Duration) -> Result<(), Error> {
        match self.mode {
            Mode::DryRun => {
                (self.pause)(time);
                Ok(())
            }
            Mode::Background | Mode::Drive => self.stop_key.wait(platform, time, &mut *self.pause),
        }
    }
}

const fn millis(millis: u32) -> Duration {
    Duration::from_millis(millis as u64)
}

/// Whether two reads of a window list the same elements at the same places.
fn reads_as(one: Option<&Snapshot>, other: Option<&Snapshot>) -> bool {
    one.map(Snapshot::elements) == other.map(Snapshot::elements)
}
