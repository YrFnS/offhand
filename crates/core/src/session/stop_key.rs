//! The stop key: the person at the machine presses it, and the session
//! runs nothing more.

use std::time::{Duration, Instant};

use crate::actions::Key;
use crate::config::Safety;
use crate::error::{Error, ErrorCode};
use crate::platform::{InputEvent, InputKey, Platform};

/// The longest a `wait` line sleeps between two looks at the stop key. A
/// stop ends a wait within 100 ms, and a sleep can overrun.
const SLICE: Duration = Duration::from_millis(50);

/// Whether `presses`, oldest first, hold `count` in a row whose first is no
/// more than `within` before its last. `count` is at least 1.
pub(super) fn is_stop(presses: &[Instant], count: usize, within: Duration) -> bool {
    presses.windows(count).any(|run| {
        let ends = run.first().zip(run.last());
        ends.is_some_and(|(first, last)| last.duration_since(*first) <= within)
    })
}

/// One session's watch on its stop key. Once the person has stopped the
/// session it stays stopped: nothing here lifts it.
pub(super) struct StopKey {
    /// The key, or why `safety.stop_key` names none.
    key: Result<Key, Error>,
    count: usize,
    within: Duration,
    /// How long after offhand's own event of the key a press of it still
    /// counts as offhand's.
    settle: Duration,
    /// The moments in which offhand itself was posting the key, first and
    /// last included. None until it posts it.
    own: Option<(Instant, Instant)>,
    /// The latest presses that a later one could still complete, oldest
    /// first: fewer than `count`.
    recent: Vec<Instant>,
    stopped: bool,
}

impl StopKey {
    pub fn from_settings(safety: &Safety) -> Self {
        Self {
            key: safety.watched_key(),
            // A loaded config holds no zero; a hand-made one might.
            count: usize::from(safety.stop_presses).max(1),
            within: Duration::from_millis(u64::from(safety.stop_millis)),
            settle: Duration::from_millis(u64::from(safety.stop_settle_millis)),
            own: None,
            recent: Vec::new(),
            stopped: false,
        }
    }

    /// Whether the person has stopped the session.
    pub const fn stopped(&self) -> bool {
        self.stopped
    }

    /// Asks the platform what the person pressed since the last look. `Ok`
    /// only while the session may act: `refused` once the person has
    /// stopped it, and `refused` for as long as the key cannot be watched,
    /// because a session nobody can stop does not act.
    pub fn check(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let cannot_watch = |error: &Error| {
            Error::new(
                ErrorCode::Refused,
                format!(
                    "the stop key cannot be watched ({}: {}), and a session that the person at \
                     the machine cannot stop does not act",
                    error.code.as_str(),
                    error.message
                ),
            )
        };
        let key = *self.key.as_ref().map_err(cannot_watch)?;
        if !self.stopped {
            let pressed = platform
                .presses(key)
                .map_err(|error| cannot_watch(&error))?;
            // offhand's own presses, as `posting` noted them, are left out.
            let own = self.own.map(|(first, last)| first..=last);
            let persons = |press: &Instant| own.as_ref().is_none_or(|own| !own.contains(press));
            self.recent.extend(pressed.into_iter().filter(persons));
            self.stopped = is_stop(&self.recent, self.count, self.within);
            let spare = self.recent.len().saturating_sub(self.count - 1);
            self.recent.drain(..spare);
        }
        if self.stopped {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "the person at the machine stopped the session with the stop key ({key}); \
                     it runs nothing more"
                ),
            ));
        }
        Ok(())
    }

    /// Posts one event of a drive line through `post`. The watch cannot
    /// tell a key offhand posts from one the person presses, so when the
    /// event is the stop key itself going down or up, the moments around
    /// it are noted as offhand's own: from just before the first such
    /// event to the settle time after the latest. `check` leaves out the
    /// presses stamped inside them. An event more than the settle time
    /// after the one before it begins new moments.
    ///
    /// shortcut: a press the person makes inside those moments is not seen,
    /// and they must press again; upgrade when a platform can tell its own
    /// input from the person's.
    pub fn posting(
        &mut self,
        event: &InputEvent,
        post: impl FnOnce() -> Result<(), Error>,
    ) -> Result<(), Error> {
        let own = self.key.as_ref().is_ok_and(|key| {
            let key = InputKey::Key(*key);
            *event == InputEvent::KeyDown(key) || *event == InputEvent::KeyUp(key)
        });
        if !own {
            return post();
        }
        let now = Instant::now();
        let first = match self.own {
            Some((first, last)) if now <= last => first,
            Some(_) | None => now,
        };
        // Noted also when the post fails: the key may have gone out.
        let posted = post();
        self.own = Some((first, Instant::now() + self.settle));
        posted
    }

    /// A `wait` line: sleeps `time` through `sleep`, in slices with a look
    /// at the stop key after each, so a stop ends the wait early.
    pub fn wait(
        &mut self,
        platform: &mut dyn Platform,
        time: Duration,
        sleep: &mut dyn FnMut(Duration),
    ) -> Result<(), Error> {
        let mut left = time;
        while !left.is_zero() {
            let slice = left.min(SLICE);
            sleep(slice);
            left -= slice;
            self.check(platform)?;
        }
        Ok(())
    }
}
