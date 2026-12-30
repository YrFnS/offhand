//! The window once it has come to rest after a batch.
//!
//! What a batch did can show in parts: a pane opens and fills, a page
//! loads. A caller that shows its model the window next would show it
//! halfway, and the model would spend a reply on a `wait` line. So the
//! window is read, and read again after a quiet time, until two reads in a
//! row list the same, for a bounded time. The idea is Glide's
//! (`SettleTracker`); no code of it is here.
//!
//! A long window is not read whole each time: a page of 6000 elements took
//! Windows 1.3 s, and what it shows on screen 0.4 s. More of it than
//! `limits.snapshot_elements` allows is not printed anyway, so what is off
//! screen is not waited for (see `Platform::moved`).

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
    /// Whether `same` was said of what is on screen alone, and nobody
    /// knows of the rest of the window.
    pub on_screen_only: bool,
}

impl Settled<'_> {
    /// Whether the window changed and shows nothing new: the same elements with
    /// the same names and values, and only the focus, a state or a place is
    /// another. A press moves the focus at once and can bring a page a second
    /// later, which no wait is sure to be long enough for, so the caller is
    /// told. That nothing changed at all it is told as it is.
    pub fn early(&self) -> bool {
        (self.before.as_ref()).is_some_and(|before| before.says_as(self.snapshot))
    }
}

impl Session {
    /// Reads the window once when it reads as the current snapshot lists
    /// it. Otherwise it reads it into a new one, when two reads
    /// `limits.settle_quiet_millis` apart are the same, or as it is after
    /// `limits.settle_most_millis`. A look after the batch that read the whole
    /// window counts as the first of those reads, and as the only one when it
    /// read as the snapshot lists. It fails as `observe` does, and when
    /// the person stops the session meanwhile. What is off screen of a long
    /// window is read, and not waited for.
    ///
    /// It follows a batch and stands for no `observe` a caller asked for.
    /// The picture last sent stays the one a point is a pixel of. A window
    /// that reads as before keeps the snapshot's number, since every ref
    /// still names what it named, and the element the last `focus` line
    /// named on the agent's own desktop stays the one typed text goes to.
    /// In a window that changed, that element may be another one that looks
    /// the same, a row further down for one, so it is forgotten. A window
    /// where the OS says that such a row took another's place has changed,
    /// though it reads as before (see `Snapshot::changed_places`).
    pub fn settle(&mut self, platform: &mut dyn Platform) -> Result<Settled<'_>, Error> {
        let glanced = self.glanced.take();
        if self.shows_as_glanced(glanced.as_ref()) {
            // A session whose key cannot be watched may still read.
            if let Err(stop) = self.may_act(platform)
                && self.stopped()
            {
                return Err(stop);
            }
            self.stirred = false;
            return Ok(Settled {
                number: self.number,
                snapshot: self.snapshot.as_ref().ok_or_else(no_window)?,
                before: None,
                same: true,
                on_screen_only: false,
            });
        }
        // The element typed text goes to is one of the live reading, which
        // must number it as the snapshot does that it is held against below.
        let typing = self.typing.take().filter(|id| self.holds(*id));
        let (before, number) = (self.snapshot.take(), self.number);
        let (picture, reshaped) = (self.picture.take(), self.reshaped);
        let (unseen, unread) = (self.opening.unseen, self.windows.unread);
        let observe =
            |this: &mut Self, platform: &mut dyn Platform| this.observe(platform).map(|_| ());
        let changed = |(seen, _): &(Snapshot, _)| !reads_as(Some(seen), before.as_ref());
        let (last, since) = match glanced.filter(changed) {
            Some((seen, at)) => (Some(seen), Some(at)),
            None => (before.clone(), None),
        };
        let read = self.read_at_rest(platform, (last, since), observe);
        self.opening.unseen = unseen;
        // Two rows that read alike and changed places are other elements
        // under the same numbers.
        let moved = |now: &Snapshot| before.as_ref().is_some_and(|was| now.changed_places(was));
        let same = reads_as(before.as_ref(), self.snapshot.as_ref())
            && !self.snapshot.as_ref().is_some_and(moved);
        // However often it was read, a caller is told of one snapshot.
        self.number = if read.is_ok() && !same {
            self.stop_key.side.next(number)
        } else {
            number
        };
        if read.is_err() {
            // What a read before the failure gave has no number of its own.
            self.snapshot = None;
            self.windows.unread = unread;
        }
        read?;
        (self.picture, self.reshaped) = (picture, reshaped);
        self.typing = typing.filter(|_| same);
        let snapshot = self.snapshot.as_ref().ok_or_else(no_window)?;
        Ok(Settled {
            number: self.number,
            snapshot,
            before: before.filter(|_| !same),
            same,
            on_screen_only: false,
        })
    }

    /// Whether `glanced`, the look that ended the batch, read the window as the
    /// current snapshot lists it, and no longer ago than a window has to rest.
    /// Then no other read is needed. A window that built an element anew is
    /// read again though it reads alike: the snapshot's handle of the old one
    /// names nothing any more, and the look gives none.
    fn shows_as_glanced(&mut self, glanced: Option<&(Snapshot, Duration)>) -> bool {
        let Some((seen, at)) = glanced else {
            return false;
        };
        let rested = self.now().saturating_sub(*at);
        let listed = self.snapshot.as_ref().filter(|_| self.later.is_none());
        rested <= millis(self.limits.settle_quiet_millis)
            && reads_as(Some(seen), listed)
            && listed.is_some_and(|listed| seen.same_elements(listed))
    }

    /// As `settle`, but after a batch that changed nothing a long window
    /// counts as the same while what is on screen of it is: one look and no
    /// read. The rest of it may then read otherwise (`on_screen_only`), so
    /// it is for a caller that says so and shows no window. Where a line of
    /// the batch read the window, to look a name up for one, that reading is
    /// the snapshot from then on (`takes_later`).
    pub fn settle_on_screen(&mut self, platform: &mut dyn Platform) -> Result<Settled<'_>, Error> {
        // Asked only when a change is not to be expected: it costs a look.
        let unmoved = std::mem::take(&mut self.unmoved) && self.takes_later();
        if unmoved && self.moved(platform) == Some(false) {
            self.stirred = false;
            return Ok(Settled {
                number: self.number,
                snapshot: self.snapshot.as_ref().ok_or_else(no_window)?,
                before: None,
                same: true,
                on_screen_only: true,
            });
        }
        self.settle(platform)
    }

    /// Makes the reading a line made of the window the current snapshot,
    /// under the same number, as `settle` does with its own: it lists what
    /// the snapshot lists, and the OS says of no two alike that they changed
    /// places, so every ref names what it named, and the handles behind the
    /// refs are live again. False, with nothing changed, where it lists
    /// otherwise. True with no such reading.
    fn takes_later(&mut self) -> bool {
        let Some(now) = self.later.take() else {
            return true;
        };
        let was = self.snapshot.as_ref();
        let same = reads_as(was, Some(&now)) && was.is_some_and(|was| !now.changed_places(was));
        if same {
            self.snapshot = Some(now);
        } else {
            self.later = Some(now);
        }
        same
    }

    /// Reads the window into `later` once it has come to rest, for a line
    /// that calls its element by name after one that acted: what that one
    /// brings can still be on its way, a dialog with an "OK" of its own for
    /// one, while the window behind has an "OK" too. Two reads are the same
    /// a quiet time apart then, as for `settle`. Something that comes later
    /// than that is not waited for, and only the caller knows of it.
    pub(super) fn later_at_rest(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        self.stirred = false;
        self.read_at_rest(platform, (None, None), Self::read_later)
    }

    /// Calls `read` until it lists what the one before it did, or until a look
    /// at what is on screen of a long window shows what the read before it
    /// did. A read that fails is tried again as long as there is time: a
    /// window can be unreadable while one page takes another's place. One that
    /// is gone is gone.
    ///
    /// `last` is a read from before. With `since`, when that was made, it is
    /// the first of those that show the window at rest, so the next comes a
    /// quiet time after it. Without, it is what the window may still read as,
    /// however long ago that was read.
    fn read_at_rest(
        &mut self,
        platform: &mut dyn Platform,
        (mut last, since): (Option<Snapshot>, Option<Duration>),
        read: fn(&mut Self, &mut dyn Platform) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let quiet = millis(self.limits.settle_quiet_millis);
        let most = millis((self.limits.settle_most_millis).min(self.limits.wait_millis));
        let now = self.now();
        let until = since.unwrap_or(now).saturating_add(most);
        if let Some(at) = since {
            let left = at.saturating_add(quiet).min(until).saturating_sub(now);
            if !left.is_zero() {
                self.rest_watched(platform, left)?;
            }
        }
        loop {
            let read = read(self, platform);
            let gone = |error: &Error| error.code == ErrorCode::StaleRef;
            if quiet.is_zero() || self.stopped() || read.as_ref().is_err_and(gone) {
                return read;
            }
            if read.is_ok() && reads_as(last.as_ref(), self.live()) {
                return read;
            }
            if self.now() >= until {
                return read;
            }
            match self.look_at_rest(platform, quiet, until)? {
                Some(false) => return read,
                // The next read can take long enough for another change.
                Some(true) => last = None,
                None => last = self.live().filter(|_| read.is_ok()).cloned(),
            }
        }
    }

    /// Sleeps `quiet` and looks at what is on screen, until a look shows
    /// what the one before it did, or the read before the first, and at
    /// the latest at `until`: whether the window moved since that read.
    /// None after a sleep when only another read can tell (see `moved`).
    fn look_at_rest(
        &mut self,
        platform: &mut dyn Platform,
        quiet: Duration,
        until: Duration,
    ) -> Result<Option<bool>, Error> {
        let mut moved = false;
        loop {
            let left = until.saturating_sub(self.now());
            if left.is_zero() {
                return Ok(Some(moved));
            }
            self.rest_watched(platform, quiet.min(left))?;
            match self.moved(platform) {
                Some(true) => moved = true,
                Some(false) => return Ok(Some(moved)),
                None => return Ok(None),
            }
        }
    }

    /// Whether what is on screen moved since the window was last read or
    /// looked at. None for a window that is printed whole, where a change
    /// off screen counts too, and when the look fails: a read says why. The
    /// next look compares with this one, so one that saw the window move is
    /// kept in mind until the window is read (`strayed`).
    pub(super) fn moved(&mut self, platform: &mut dyn Platform) -> Option<bool> {
        self.may_act(platform).ok()?;
        let snapshot = self.live()?;
        let whole = snapshot.printed(usize::MAX).len() <= self.limits.snapshot_elements;
        if whole {
            return None;
        }
        let moved = snapshot.moved(platform, self.window?).ok()?;
        self.strayed |= moved == Some(true);
        moved
    }

    /// Sleeps `time` as a `wait` line does: the person's stop ends it. A
    /// dry run watches no key, so there it only sleeps.
    pub fn rest(&mut self, platform: &mut dyn Platform, time: Duration) -> Result<(), Error> {
        match self.mode {
            Mode::DryRun => {
                (self.pause)(time);
                Ok(())
            }
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                self.stop_key.wait(platform, time, &mut *self.pause)
            }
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
