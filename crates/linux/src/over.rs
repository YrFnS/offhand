//! The time given for several waits on one connection together, beside the
//! limit each of them has.

use std::io::{Error, ErrorKind, Result};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The error of one wait that reached `limit`.
pub(crate) fn late(limit: Duration) -> Error {
    let waited = limit.as_millis();
    Error::new(
        ErrorKind::TimedOut,
        format!("no answer within {waited} ms (limits.request_millis)"),
    )
}

/// When the time that is given for several waits together is over, and how
/// long that time is. None while each wait has its own limit alone.
#[derive(Debug, Clone, Default)]
pub(crate) struct Over(Arc<Mutex<Option<(Instant, Duration)>>>);

/// Gives the time back to what it was, when dropped.
pub(crate) struct Within {
    over: Over,
    before: Option<(Instant, Duration)>,
}

impl Over {
    fn get(&self) -> Option<(Instant, Duration)> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, to: Option<(Instant, Duration)>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = to;
    }

    /// Gives all waits from now on `all` together, for as long as what it
    /// returns lives. Inside one that ends sooner it changes nothing.
    pub(crate) fn within(&self, all: Duration) -> Within {
        let before = self.get();
        let until = Instant::now() + all;
        if before.is_none_or(|(sooner, _)| until < sooner) {
            self.set(Some((until, all)));
        }
        Within {
            over: self.clone(),
            before,
        }
    }

    /// Gives all waits from now on `all` together, for good.
    pub(crate) fn lasts(&self, all: Duration) {
        self.set(Some((Instant::now() + all, all)));
    }

    /// How long a wait that may last until `until`, of `limit`, may last
    /// from now on, or the error of one that is over.
    pub(crate) fn left(&self, until: Instant, limit: Duration) -> Result<Duration> {
        let now = Instant::now();
        let left = until.saturating_duration_since(now);
        if left.is_zero() {
            return Err(late(limit));
        }
        let Some((over, all)) = self.get() else {
            return Ok(left);
        };
        let all_left = over.saturating_duration_since(now);
        if all_left.is_zero() {
            let all = all.as_millis();
            return Err(Error::new(
                ErrorKind::TimedOut,
                format!(
                    "each answer came, and not all of them within {all} ms, the most that one \
                     such look takes (it goes by limits.request_millis)"
                ),
            ));
        }
        Ok(left.min(all_left))
    }
}

impl Drop for Within {
    fn drop(&mut self) {
        self.over.set(self.before);
    }
}
