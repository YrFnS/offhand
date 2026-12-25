//! The stop key: the person at the machine presses it, and the session
//! runs nothing more. A stop asked for from outside, with `offhand stop`,
//! is looked for at the same places and has the same force.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::side::Side;
use crate::actions::Key;
use crate::agents::{Seat, Turn};
use crate::config::Safety;
use crate::error::{Error, ErrorCode};
use crate::platform::{InputEvent, InputKey, Platform, ReadPresses};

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

/// Reads `pressed`, oldest first, what a watch saw since `side` read its
/// last, and stops the session when a stop of `count` presses `within` that
/// time ends in them. `check` does so with each answer of the platform, and
/// the watch itself when more go unread than it holds, so a session that is
/// called by nobody meanwhile is stopped by the same presses.
///
/// One press is left out for each one offhand posted, as `posting` noted
/// them. Any more are the person's, and the latest of those that a later
/// one could still complete, fewer than `count`, are kept for the next time.
pub(super) fn read(side: &Side, (count, within): (usize, Duration), mut pressed: Vec<Instant>) {
    pressed.retain(|press| !side.leaves_out(*press));
    let mut recent = side.recent();
    recent.append(&mut pressed);
    if is_stop(&recent, count, within) {
        side.stop_by_key();
    }
    let spare = recent.len().saturating_sub(count - 1);
    recent.drain(..spare);
}

/// What a session stopped from outside answers.
const OUTSIDE: &str = "the person stopped this session from outside, with `offhand stop`; it runs \
                       nothing more";

/// What a session its caller stopped answers.
pub const HALTED: &str = "the session is stopped; the tool resume lifts the stop";

/// What a line answers whose call is from before such a stop, once that is
/// lifted.
pub const OVERTAKEN: &str = "the session was stopped after this call was sent, and resume does \
                             not bring its lines back: send again what is still to be done";

/// One session's watch on its stop key. Once the person has stopped the
/// session it stays stopped: nothing here lifts it.
pub(super) struct StopKey {
    /// The session's place in the list of agents, where a stop from
    /// outside is asked for. None for one that is not in it.
    pub seat: Option<Seat>,
    /// Where a stop by the key is kept, for every session of the server,
    /// and the moments in which offhand itself was posting the key.
    pub side: Side,
    /// The key, or why `safety.stop_key` names none.
    key: Result<Key, Error>,
    count: usize,
    within: Duration,
    /// How long after offhand's own event of the key a press of it still
    /// counts as offhand's.
    settle: Duration,
    /// How long to sleep after each own event of the key.
    pace: Duration,
    /// Whether the person stopped it from outside, and not with the key.
    outside: bool,
    /// Under which moment the other agents see the press that comes next.
    noted: Option<u64>,
}

impl StopKey {
    pub fn from_settings(safety: &Safety) -> Self {
        Self {
            seat: None,
            side: Side::default(),
            key: safety.watched_key(),
            // A loaded config holds no zero; a hand-made one might.
            count: usize::from(safety.stop_presses).max(1),
            within: Duration::from_millis(u64::from(safety.stop_millis)),
            settle: Duration::from_millis(u64::from(safety.stop_settle_millis)),
            pace: Duration::from_millis(u64::from(safety.stop_pace_millis)),
            outside: false,
            noted: None,
        }
    }

    /// Takes the settings of another key. The place in the list stays, and
    /// what the session shares.
    pub fn set(&mut self, safety: &Safety) {
        let (seat, side) = (self.seat.take(), self.side.clone());
        side.recent().clear();
        *self = Self {
            seat,
            side,
            ..Self::from_settings(safety)
        };
    }

    /// The key, where the setting names one.
    pub fn key(&self) -> Option<Key> {
        self.key.as_ref().ok().copied()
    }

    /// What the person does to stop the session, in words.
    pub fn said(&self) -> Option<String> {
        let key = self.key()?;
        Some(match self.count {
            1 => key.to_string(),
            count => format!("{key} {count} times"),
        })
    }

    /// Whether the person has stopped the session.
    pub fn stopped(&self) -> bool {
        self.outside || self.side.stopped_by_key()
    }

    /// Looks whether a stop was asked for from outside, and asks the
    /// platform what the person pressed since the last look. `Ok` only
    /// while the session may act: `refused` once the person has stopped
    /// it, or the other session of its server; `refused` for as long as the
    /// key cannot be watched, because a session nobody can stop does not
    /// act; and `refused` while the caller's own stop holds, which a server
    /// of two sessions takes while a batch runs, and for the call it came
    /// into also after that.
    pub fn check(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        if !self.stopped() && self.seat.as_ref().is_some_and(Seat::stop_asked) {
            self.outside = true;
        }
        if self.outside {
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
        if !self.side.stopped_by_key() {
            let pressed = platform
                .presses(key)
                .map_err(|error| cannot_watch(&error))?;
            let (side, stop) = (self.side.clone(), (self.count, self.within));
            let reader: ReadPresses = Arc::new(move |pressed| read(&side, stop, pressed));
            reader(pressed);
            platform.read_presses_by(&reader);
        }
        if self.side.stopped_by_key() {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "the person at the machine stopped the session with the stop key ({key}); \
                     it runs nothing more"
                ),
            ));
        }
        if self.side.halted() {
            return Err(Error::new(ErrorCode::Refused, HALTED));
        }
        if self.side.overtaken() {
            return Err(Error::new(ErrorCode::Refused, OVERTAKEN));
        }
        Ok(())
    }

    /// How long a line has to wait before it asks again whether `event` may
    /// be posted. None when it may now. Only a press of the stop key itself
    /// waits, and only while another agent lives: that agent's watch would
    /// take it for the person's, so all agents together press the key less
    /// often than a stop takes (see `agents::Turn`). Nothing is left out of
    /// what a watch sees, so the person's own presses count as ever.
    pub fn turn(&mut self, event: &InputEvent) -> Result<Option<Duration>, Error> {
        let (Some(seat), Ok(key)) = (&self.seat, &self.key) else {
            return Ok(None);
        };
        if *event != InputEvent::KeyDown(InputKey::Key(*key)) {
            return Ok(None);
        }
        // The settle time too: a watch stamps a press a little after it.
        let turn = seat.turn(self.count - 1, self.within + self.settle);
        let turn = turn.map_err(|error| {
            error.context(
                "the stop key was not pressed, since it cannot be told whether that would stop \
                 other agents",
            )
        })?;
        match turn {
            Turn::Alone => Ok(None),
            Turn::Now(noted) => {
                self.noted = Some(noted);
                Ok(None)
            }
            Turn::Later(time) => Ok(Some(time)),
            Turn::Never => Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "`{key}` is the stop key, and one press of it stops every agent \
                     (safety.stop_presses is 1). Other agents run, so it was not pressed"
                ),
            )),
        }
    }

    /// Posts one event of a drive line through `post`. The watch cannot
    /// tell a key offhand posts from one the person presses, so when the
    /// event is the stop key itself going down or up, the moments around
    /// it are noted as offhand's own: from just before the first such
    /// event to the settle time after the latest. Of the presses stamped
    /// inside them, `check` leaves out as many as offhand posted there,
    /// and every one beyond that number is the person's. An event more
    /// than the settle time after the one before it begins new moments,
    /// with a new count: what the old ones did not use is gone. The other
    /// session of a server is told of them too (see `side`).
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
        self.side.posts(down, self.pace + self.settle);
        // Paced also when the post fails: the key may have gone out. But a
        // press whose post failed hides none: counted as the person's, it
        // can only stop the session, never keep a stop from being seen.
        let posted = post();
        sleep(self.pace);
        // After the sleep, so a pace longer than the settle time does not
        // part a press from its own moments.
        self.side.posted(down && posted.is_err(), self.settle);
        if let (Some(seat), Some(noted)) = (&self.seat, self.noted.take()) {
            seat.turned(noted);
        }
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
