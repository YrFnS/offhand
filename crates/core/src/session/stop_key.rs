//! The stop key: the person at the machine presses it, and the session
//! runs nothing more. A stop asked for from outside, with `offhand stop`,
//! is looked for at the same places and has the same force.

use std::time::{Duration, Instant};

use crate::actions::Key;
use crate::agents::Seat;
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

/// A stretch of moments in which offhand itself was posting the stop key.
#[derive(Clone, Copy)]
struct Own {
    /// Just before its first event of the key.
    first: Instant,
    /// The settle time after its latest.
    last: Instant,
    /// How many times it pressed the key in them.
    pressed: usize,
    /// How many presses stamped inside them were left out so far.
    left_out: usize,
}

/// How the person stopped a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// With the stop key.
    Key,
    /// From outside, with `offhand stop`.
    Outside,
}

/// What a session stopped from outside answers.
const OUTSIDE: &str = "the person stopped this session from outside, with `offhand stop`; it runs \
                       nothing more";

/// One session's watch on its stop key. Once the person has stopped the
/// session it stays stopped: nothing here lifts it.
pub(super) struct StopKey {
    /// The session's place in the list of agents, where a stop from
    /// outside is asked for. None for one that is not in it.
    pub seat: Option<Seat>,
    /// The key, or why `safety.stop_key` names none.
    key: Result<Key, Error>,
    count: usize,
    within: Duration,
    /// How long after offhand's own event of the key a press of it still
    /// counts as offhand's.
    settle: Duration,
    /// How long to sleep after each own event of the key.
    pace: Duration,
    /// The latest moments in which offhand itself was posting the key.
    /// None until it posts it.
    own: Option<Own>,
    /// The latest presses that a later one could still complete, oldest
    /// first: fewer than `count`.
    recent: Vec<Instant>,
    stopped: Option<By>,
}

impl StopKey {
    pub fn from_settings(safety: &Safety) -> Self {
        Self {
            seat: None,
            key: safety.watched_key(),
            // A loaded config holds no zero; a hand-made one might.
            count: usize::from(safety.stop_presses).max(1),
            within: Duration::from_millis(u64::from(safety.stop_millis)),
            settle: Duration::from_millis(u64::from(safety.stop_settle_millis)),
            pace: Duration::from_millis(u64::from(safety.stop_pace_millis)),
            own: None,
            recent: Vec::new(),
            stopped: None,
        }
    }

    /// Takes the settings of another key. The place in the list stays.
    pub fn set(&mut self, safety: &Safety) {
        let seat = self.seat.take();
        *self = Self {
            seat,
            ..Self::from_settings(safety)
        };
    }

    /// Whether the person has stopped the session.
    pub const fn stopped(&self) -> bool {
        self.stopped.is_some()
    }

    /// Whether they stopped it from outside, and not with the key.
    const fn stopped_outside(&self) -> bool {
        matches!(self.stopped, Some(By::Outside))
    }

    /// Looks whether a stop was asked for from outside, and asks the
    /// platform what the person pressed since the last look. `Ok` only
    /// while the session may act: `refused` once the person has stopped
    /// it, and `refused` for as long as the key cannot be watched, because
    /// a session nobody can stop does not act.
    pub fn check(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        if self.stopped.is_none() && self.seat.as_ref().is_some_and(Seat::stop_asked) {
            self.stopped = Some(By::Outside);
        }
        if self.stopped_outside() {
            return Err(Error::new(ErrorCode::Refused, OUTSIDE));
        }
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
        if self.stopped.is_none() {
            let pressed = platform
                .presses(key)
                .map_err(|error| cannot_watch(&error))?;
            for press in pressed {
                // One press is left out for each one offhand posted, as
                // `posting` noted them. Any more are the person's.
                match &mut self.own {
                    Some(own)
                        if (own.first..=own.last).contains(&press)
                            && own.left_out < own.pressed =>
                    {
                        own.left_out += 1;
                    }
                    Some(_) | None => self.recent.push(press),
                }
            }
            if is_stop(&self.recent, self.count, self.within) {
                self.stopped = Some(By::Key);
            }
            let spare = self.recent.len().saturating_sub(self.count - 1);
            self.recent.drain(..spare);
        }
        if self.stopped.is_some() {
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
    /// event to the settle time after the latest. Of the presses stamped
    /// inside them, `check` leaves out as many as offhand posted there,
    /// and every one beyond that number is the person's. An event more
    /// than the settle time after the one before it begins new moments,
    /// with a new count: what the old ones did not use is gone.
    ///
    /// After such an event, and after no other, it sleeps the pace through
    /// `sleep`: the key stays down, and then up, long enough for a watch
    /// that looks every few milliseconds to report each own press as one.
    /// So the watch reports as many presses as were posted, and none is
    /// left to hide a press of the person's.
    ///
    /// shortcut: the presses left out are the first ones stamped inside the
    /// moments, whoever made them. A press of the person's goes unseen only
    /// in place of an own press the watch misses despite the pace (its
    /// thread stalled for longer), and they must press again; upgrade when
    /// a platform can tell its own input from the person's.
    pub fn posting(
        &mut self,
        event: &InputEvent,
        post: impl FnOnce() -> Result<(), Error>,
        sleep: &mut dyn FnMut(Duration),
    ) -> Result<(), Error> {
        let Ok(key) = self.key.as_ref().map(|key| InputKey::Key(*key)) else {
            return post();
        };
        let down = *event == InputEvent::KeyDown(key);
        if !down && *event != InputEvent::KeyUp(key) {
            return post();
        }
        let now = Instant::now();
        let mut own = match self.own {
            Some(own) if now <= own.last => own,
            Some(_) | None => Own {
                first: now,
                last: now,
                pressed: 0,
                left_out: 0,
            },
        };
        // Paced also when the post fails: the key may have gone out. But a
        // press whose post failed hides none: counted as the person's, it
        // can only stop the session, never keep a stop from being seen.
        let posted = post();
        own.pressed = own
            .pressed
            .saturating_add(usize::from(down && posted.is_ok()));
        sleep(self.pace);
        // After the sleep, so a pace longer than the settle time does not
        // part a press from its own moments.
        own.last = Instant::now() + self.settle;
        self.own = Some(own);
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
