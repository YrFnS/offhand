//! Work that waits on another program, done on a thread of its own so that a
//! program that hangs cannot hang offhand. The wait has a limit, and so has
//! the number of threads that are left behind by work that never came back.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

/// The most threads one `Aside` leaves behind at a time. Each holds its
/// stack and what its work had made so far, a whole picture for one.
// shortcut: a constant, not a setting. It is reached only where a program
// hangs again and again, and with a higher one the next call would hang too.
const LEFT_MOST: usize = 8;

/// One kind of work that may not come back. A platform crate keeps one of
/// these for each kind, as a `static`, so that a kind that hangs does not
/// hold back another.
#[derive(Debug, Default)]
pub struct Aside {
    /// How many threads are left behind now: nobody waits for them any more,
    /// and their work has not ended.
    pub(super) left: AtomicUsize,
}

/// Why the work gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missed {
    /// The time was up. Nothing cancels the work: what it asked for may
    /// still be done.
    Late,
    /// The work panicked, so nothing says how far it came.
    Panicked,
    /// It was not begun, because this many threads are left behind already.
    Full(usize),
}

/// The end of a thread's work: what comes first of this and the end of the
/// wait for it leaves a mark, and what comes second finds it.
struct End {
    of: &'static Aside,
    first: Arc<AtomicBool>,
}

impl Drop for End {
    fn drop(&mut self) {
        if self.first.swap(true, Ordering::AcqRel) {
            // It was counted as left behind, and is no longer.
            self.of.left.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl Aside {
    pub const fn new() -> Self {
        Self {
            left: AtomicUsize::new(0),
        }
    }

    /// What `work` returns, when it returns within `timeout`. It runs on a
    /// thread of its own, which is left behind when it takes longer. While
    /// `LEFT_MOST` of them have not ended, no work is begun. Callers on
    /// several threads that ask at the same moment can each leave one more.
    pub fn run<T: Send + 'static>(
        &'static self,
        timeout: Duration,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Missed> {
        let left = self.left.load(Ordering::Acquire);
        if left >= LEFT_MOST {
            return Err(Missed::Full(left));
        }
        let first = Arc::new(AtomicBool::new(false));
        let end = End {
            of: self,
            first: Arc::clone(&first),
        };
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            // Dropped after the work, on every way out of it.
            let _end = end;
            // The receiver is gone once the wait below has timed out.
            _ = sender.send(work());
        });
        match receiver.recv_timeout(timeout) {
            Ok(answer) => Ok(answer),
            Err(RecvTimeoutError::Timeout) => {
                // Counted first: the thread takes it off when it ends second.
                self.left.fetch_add(1, Ordering::AcqRel);
                if first.swap(true, Ordering::AcqRel) {
                    self.left.fetch_sub(1, Ordering::AcqRel);
                }
                Err(Missed::Late)
            }
            // The sender goes unused only when the work unwinds past it.
            Err(RecvTimeoutError::Disconnected) => Err(Missed::Panicked),
        }
    }
}
