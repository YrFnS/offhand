//! A line that reads the window while it runs, again and again until it
//! sees what it is after: `wait "text"`, and `names` for a line that calls
//! its element by name.
//!
//! Such a reading ends the life of the handles the caller's numbers stand
//! on (`Platform::snapshot`), so the session keeps it beside the snapshot
//! the caller was shown, as `later`, and acts through its handles. The
//! numbers are good after it as long as every element has the role and the
//! name it had, which is what a mark compares (`Snapshot::mark`), and stale
//! from then on otherwise.

use std::time::Duration;

use super::batch::Session;
use super::own_desktop::no_window;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Snapshot};
use crate::platform::Platform;
use crate::text::{fold, quote};

/// The least rest between two looks. After a look that took longer it rests
/// as long as that took, so a slow app has half its time to itself.
const REST: Duration = Duration::from_millis(100);

/// How many times as long as a whole read of a long window took it is only
/// looked at, before it is read again for what is off screen.
const PER_READ: u32 = 5;

/// The most characters of the awaited text an error repeats.
const SAID_CHARS: usize = 40;

impl Session {
    /// The reading whose handles are good: the last a line made, or the one
    /// the caller was shown.
    pub(super) fn live(&self) -> Option<&Snapshot> {
        self.later.as_ref().or(self.snapshot.as_ref())
    }

    /// Whether the numbers of the snapshot the caller was shown name the
    /// same elements in the live reading.
    pub(super) fn numbers_hold(&self) -> bool {
        self.later.is_none() || same_numbers(self.snapshot.as_ref(), self.later.as_ref())
    }

    /// Reads the window into `later`. The element typed text goes to is one
    /// of the reading before, so it is forgotten when its number may not be
    /// that element's any more.
    fn read_later(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let window = self.window.ok_or_else(no_window)?;
        let typing = self.typing.take();
        // A read that fails ends the old handles too: a line that has one
        // is `stale_ref` from then on.
        let before = self.later.take();
        let now = Snapshot::read(platform, window)?;
        let same = same_numbers(before.as_ref().or(self.snapshot.as_ref()), Some(&now));
        self.typing = typing.filter(|_| same);
        self.later = Some(now);
        Ok(())
    }

    /// Reads the window until `seen` finds in it what the line is after,
    /// and for `most` milliseconds: what it found, or None. The person's
    /// stop ends the rest between two looks at once, as it ends a `wait`.
    ///
    /// A long window is read whole again only once what is on screen of it
    /// moved (see `Platform::moved`), now and then for the rest of it (see
    /// `PER_READ`), and a last time when time is up. A read that fails is
    /// tried again too, as `settle` does: a window can be unreadable while
    /// one page takes another's place.
    pub(super) fn look_until<T>(
        &mut self,
        platform: &mut dyn Platform,
        most: u32,
        mut seen: impl FnMut(&Snapshot) -> Option<T>,
    ) -> Result<Option<T>, Error> {
        let until = self.now() + Duration::from_millis(most.into());
        loop {
            let started = self.now();
            let read = self.read_later(platform);
            if let Err(gone) = &read
                && gone.code == ErrorCode::StaleRef
            {
                return Err(gone.clone());
            }
            let found = self.later.as_ref().and_then(&mut seen);
            if found.is_some() {
                return Ok(found);
            }
            let mut looked = self.now();
            let mut rest = REST.max(looked.saturating_sub(started));
            let again = looked + rest * PER_READ;
            let mut skipped = false;
            loop {
                let left = until.saturating_sub(looked);
                if left.is_zero() && skipped {
                    break;
                }
                if left.is_zero() {
                    return read.map(|()| None);
                }
                self.rest_watched(platform, rest.min(left))?;
                let started = self.now();
                if read.is_err() || started >= again || self.moved(platform) != Some(false) {
                    break;
                }
                looked = self.now();
                rest = REST.max(looked.saturating_sub(started));
                skipped = true;
            }
        }
    }

    /// Sleeps `time` as a `wait` line does: the person's stop ends it, and
    /// in drive mode their own input.
    fn rest_watched(&mut self, platform: &mut dyn Platform, time: Duration) -> Result<(), Error> {
        match self.mode {
            Mode::DryRun | Mode::Background => self.rest(platform, time),
            Mode::Drive => {
                let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
                self.person.wait(platform, stop_key, time, sleep)
            }
        }
    }

    /// `wait "text"`. The value of a password field is in no reading, so no
    /// text is looked for there. A dry run waits for nothing, as with a time.
    pub(super) fn wait_for(
        &mut self,
        platform: &mut dyn Platform,
        text: &str,
        gone: bool,
        millis: Option<u32>,
    ) -> Result<(), Error> {
        let most = millis.unwrap_or(self.limits.wait_millis);
        match self.mode {
            Mode::DryRun => return Ok(()),
            Mode::Background | Mode::Drive => {}
        }
        let wanted = fold(text);
        let holds = |held: &str| fold(held).contains(&wanted);
        let shown =
            |element: &Element| holds(&element.name) || element.value.as_deref().is_some_and(holds);
        let ended = self.look_until(platform, most, |now| {
            (now.elements().iter().any(shown) != gone).then_some(())
        })?;
        ended.ok_or_else(|| {
            let what = if gone {
                "was still there"
            } else {
                "was not seen"
            };
            let text = quote(text, SAID_CHARS);
            Error::new(
                ErrorCode::StaleRef,
                format!("the text {text} {what} after {most} ms"),
            )
        })
    }
}

/// Whether every element has the same number, role and name in both.
fn same_numbers(one: Option<&Snapshot>, other: Option<&Snapshot>) -> bool {
    let (Some(one), Some(other)) = (one, other) else {
        return false;
    };
    let named = |element: &Element| (element.role, element.name.clone());
    let (one, other) = (one.elements(), other.elements());
    one.len() == other.len() && one.iter().map(named).eq(other.iter().map(named))
}
