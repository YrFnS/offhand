//! One question of offhand at a time on a person's screen.
//!
//! Each question keeps itself above every other window, so two of them at
//! once would take the top from each other at the same place, and a click
//! meant for one could land on the other. A question therefore waits for
//! its turn, which every offhand of the session shares by a name. The
//! wait is part of its own time: one whose turn does not come before its
//! deadline was never shown, and that is no answer.
//!
//! It fails closed. When Windows gives no turn at all, the question is
//! not asked. A program that holds the name keeps every question from
//! being asked, and none from being refused.

use std::time::Instant;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Answer;
use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED_0, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{
    MWMO_NONE, MsgWaitForMultipleObjectsEx, PEEK_MESSAGE_REMOVE_TYPE, QS_ALLINPUT,
};
use windows::core::{Owned, PCWSTR, w};

use super::{dispatch, next, quits};

/// The name the offhands of one session share. A session has one screen,
/// and a question for an agent on a desktop of its own is shown on the
/// person's too.
pub(super) const NAME: PCWSTR = w!("Local\\offhand question");

/// Every message of the thread, of whatever kind.
const ALL: PEEK_MESSAGE_REMOVE_TYPE = PEEK_MESSAGE_REMOVE_TYPE(0);

/// The turn to show a question, held until it is dropped.
pub(crate) struct Turn(Owned<HANDLE>);

impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: this thread took the mutex in `take`, and the handle is
        // closed only after this.
        _ = unsafe { ReleaseMutex(*self.0) };
    }
}

fn cannot(error: &windows::core::Error) -> Error {
    let why = error.message();
    Error::new(
        ErrorCode::Io,
        format!("Windows gave the question no turn to be shown, so nobody was asked: {why}"),
    )
}

impl Turn {
    /// Waits until no other question that goes by `name` is shown, for no
    /// longer than to `deadline`, and serves the messages of this thread
    /// meanwhile. In place of the turn it gives the answer of a question
    /// that was never shown: none in time, or a no for a thread that is
    /// asked to end.
    pub(crate) fn take(name: PCWSTR, deadline: Instant) -> Result<Result<Self, Answer>, Error> {
        // SAFETY: the name ends in a zero and outlives the call. The handle
        // is this function's own, and `Owned` closes it once.
        let mutex = unsafe { CreateMutexW(None, false, name).map(|mutex| Owned::new(mutex)) };
        let mutex = mutex.map_err(|error| cannot(&error))?;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(Err(Answer::TimedOut));
            }
            // `ask` holds the wait under the number that means for ever.
            let millis = u32::try_from(left.as_millis()).unwrap_or(1).max(1);
            // SAFETY: the handle is open, and the slice outlives the call.
            let woke = unsafe {
                MsgWaitForMultipleObjectsEx(Some(&[*mutex]), millis, QS_ALLINPUT, MWMO_NONE)
            };
            // A holder that ended without giving the turn back had no
            // question on the screen any more.
            if woke == WAIT_OBJECT_0 || woke == WAIT_ABANDONED_0 {
                return Ok(Ok(Self(mutex)));
            }
            if woke == WAIT_FAILED {
                return Err(cannot(&windows::core::Error::from_thread()));
            }
            while let Some(message) = next(ALL) {
                if quits(&message) {
                    return Ok(Err(Answer::No));
                }
                dispatch(&message);
                if Instant::now() >= deadline {
                    return Ok(Err(Answer::TimedOut));
                }
            }
        }
    }
}

/// Whether a question that goes by `name` has the turn now. It is for a
/// thread that asks none: the one that has the turn would be told that
/// nobody has. Where Windows cannot tell, one counts as shown.
pub(crate) fn taken(name: PCWSTR) -> bool {
    // SAFETY: the name ends in a zero and outlives the call. The handle is
    // this function's own, and `Owned` closes it once.
    let mutex = unsafe { CreateMutexW(None, false, name).map(|mutex| Owned::new(mutex)) };
    let Ok(mutex) = mutex else {
        return true;
    };
    // SAFETY: the handle is open, and the call waits for no time.
    let free = unsafe { WaitForSingleObject(*mutex, 0) };
    if free != WAIT_OBJECT_0 && free != WAIT_ABANDONED_0 {
        return true;
    }
    // It was free, and is again at once: no question waits for this look.
    // SAFETY: this thread took the mutex just above.
    _ = unsafe { ReleaseMutex(*mutex) };
    false
}
