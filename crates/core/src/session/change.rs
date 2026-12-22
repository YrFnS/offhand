//! After a batch that acted: looks at the session's window again, a
//! bounded number of times, until it shows something else than the
//! snapshot the batch started from.
//!
//! An act can report success and change nothing, and an app can take a
//! moment to show what an act did. The caller is told which it was. That
//! is a fact about the screen, never a failure of the batch.

use std::time::Duration;

use super::fresh;
use super::stop_key::StopKey;
use crate::actions::Command;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::perception::Snapshot;
use crate::platform::Platform;

/// What a batch saw of its window once its lines had run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// It did not look: a dry run, no line that acts ran, no snapshot is
    /// current to compare with, the person had stopped the session, or
    /// `limits.change_looks` is 0.
    NotLooked,
    /// It did not look, and nothing was there to see: a line that ran found
    /// its element already as it asks and did nothing, and no other line
    /// that ran acts. Background and drive mode only.
    Already,
    /// Look number `looks` showed something else than the snapshot.
    Changed { looks: u32 },
    /// Every one of the `looks` looks that `limits.change_looks` allows
    /// showed what the snapshot lists.
    Unchanged { looks: u32 },
    /// After `looks` looks that showed no change, the next one was not
    /// taken, for the reason `error` gives: the window could not be read,
    /// or the person stopped the session meanwhile.
    Unknown { looks: u32, error: Error },
}

/// Whether a line that ran may have changed the screen.
pub(super) const fn acts(command: &Command) -> bool {
    match command {
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Key { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. } => true,
        // A pause and a question to the person do nothing to the window.
        Command::Wait { .. } | Command::Confirm { .. } => false,
    }
}

/// Looks at the window of `snapshot` up to `limits.change_looks` times,
/// until it differs from `snapshot`. Between two looks it sleeps
/// `limits.change_pause_millis` as a `wait` line does, so the person's
/// stop ends the waiting; with no pause it still looks at the stop key
/// before each look after the first. It acts on nothing and leaves
/// `snapshot` and the handles behind its refs as they were.
pub(super) fn after_batch(
    platform: &mut dyn Platform,
    snapshot: &Snapshot,
    limits: &Limits,
    stop_key: &mut StopKey,
    sleep: &mut dyn FnMut(Duration),
) -> Screen {
    let pause = Duration::from_millis(u64::from(limits.change_pause_millis));
    for looks in 0..limits.change_looks {
        let waited = match looks {
            0 => Ok(()),
            // A wait of no time looks at no stop key, and a look can last
            // long enough for the person to press it.
            _ if pause.is_zero() => stop_key.check(platform),
            _ => stop_key.wait(platform, pause, sleep),
        };
        match waited.and_then(|()| differs(platform, snapshot, limits.snapshot_elements)) {
            Ok(true) => return Screen::Changed { looks: looks + 1 },
            Ok(false) => {}
            Err(error) => return Screen::Unknown { looks, error },
        }
    }
    match limits.change_looks {
        0 => Screen::NotLooked,
        looks => Screen::Unchanged { looks },
    }
}

/// Whether the window shows something else than `snapshot` lists: one of
/// its elements is gone, or is no longer what the snapshot would list it
/// as. That is what a ref depends on and what a snapshot line prints (the
/// role, the name, the value, the state and the commands), and the place
/// on screen besides: a scroll moves elements and changes nothing else
/// about them, and drive mode points at the place. A password field's
/// value is never compared, here as in a snapshot: `fresh` drops it.
///
/// The whole window is compared, not only the elements the lines touched:
/// what a press does shows elsewhere as a rule (a field fills, a pane
/// opens, the focus moves) while the button pressed stays as it was.
///
/// Each listed element is read again through its handle, and the window
/// is not read as a whole, because `Platform::snapshot` ends the life of
/// the handles the caller's refs stand on.
///
/// shortcut: an element that appeared since the snapshot, or one that said
/// nothing then, is seen only when a listed one changed with it, and a
/// look costs a request or two for each listed element, so it reads only
/// those an unfiltered snapshot prints with `most`
/// (`limits.snapshot_elements`); upgrade when a platform can read a whole
/// window and keep the handles it gave out.
fn differs(platform: &mut dyn Platform, snapshot: &Snapshot, most: usize) -> Result<bool, Error> {
    for listed in snapshot.printed(most) {
        let Some(handle) = snapshot.handle(listed.id) else {
            continue;
        };
        let now = match platform.element(handle) {
            Ok(now) => now,
            // The element is gone, or its whole window is.
            Err(gone) if gone.code == ErrorCode::StaleRef => return Ok(true),
            Err(error) => return Err(error),
        };
        if fresh::element(listed.id, listed.depth, now) != *listed {
            return Ok(true);
        }
    }
    Ok(false)
}
