//! After a batch that acted: looks at the session's window again, a
//! bounded number of times, until it shows something else than the
//! snapshot the batch started from.
//!
//! An act can report success and change nothing, and an app can take a
//! moment to show what an act did. The caller is told which it was. That
//! is a fact about the screen, never a failure of the batch.

use std::time::Duration;

use super::batch::Session;
use super::glance::Looks;
use super::stop_key::StopKey;
use crate::actions::Command;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Snapshot};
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
    /// that ran acts. Not in a dry run.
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
pub(super) fn acts(command: &Command) -> bool {
    match command {
        Command::Named(named) => acts(named.line()),
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Key { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Upload { .. } => true,
        // Neither the clipboard, a pause nor a question to the person does
        // anything to the window.
        Command::Clipboard { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => false,
    }
}

impl Session {
    /// What the window shows once the lines have run: `acted` when one of
    /// them may have changed it, and `already` when one found its element
    /// already as it asks and none got as far as acting. That one gives the
    /// window no reason to change, so the batch does not look for a change
    /// on its account. A line that read the window itself has looked. A piece
    /// of a batch says only the second: the look follows the last piece.
    pub(super) fn screen_after(
        &mut self,
        platform: &mut dyn Platform,
        acted: bool,
        already: bool,
    ) -> Screen {
        if self.more_to_come {
            return if already {
                Screen::Already
            } else {
                Screen::NotLooked
            };
        }
        let read = self.later.as_ref().map(Snapshot::elements);
        match (self.mode, &self.snapshot) {
            (Mode::DryRun, Some(_) | None) => Screen::NotLooked,
            (Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive, Some(snapshot))
                if read.is_some_and(|read| read != snapshot.elements()) =>
            {
                Screen::Changed { looks: 1 }
            }
            (Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive, Some(snapshot))
                if acted && !self.stop_key.stopped() =>
            {
                let live = self.later.as_ref().unwrap_or(snapshot);
                let mut looks = Looks::at(self.window, live, &self.limits, self.strayed);
                let (limits, stop_key, pause) = (&self.limits, &mut self.stop_key, &mut self.pause);
                let look = || after_batch(platform, &mut looks, limits, stop_key, &mut **pause);
                let screen = self.clock.response(look);
                self.strayed = looks.strayed;
                let seen = looks.seen;
                self.glanced = seen.map(|seen| (seen, self.now()));
                screen
            }
            (Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive, Some(_) | None)
                if already && !acted =>
            {
                Screen::Already
            }
            (Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive, Some(_) | None) => {
                Screen::NotLooked
            }
        }
    }

    /// Whether `differs` looks at every element the lines of a batch act
    /// on, `named`, and at `typing`, which its keys went to unnamed. One of
    /// a long window that a filter found may not be printed: what a line did
    /// to it, or that it is gone, is then no part of what was seen. Nor is
    /// one a line called by a name that was not looked up, which has the
    /// number 0. One that was has its number in the reading the line made,
    /// which is its number in the snapshot wherever the batch saw no change:
    /// a reading that lists otherwise is a change (`screen_after`).
    pub(super) fn printed_all(
        &self,
        named: impl Iterator<Item = u32>,
        typing: Option<u32>,
    ) -> bool {
        self.snapshot.as_ref().is_some_and(|snapshot| {
            let printed = snapshot.printed(self.limits.snapshot_elements);
            let is_printed = |id| printed.iter().any(|element| element.id == id);
            named.chain(typing).all(is_printed)
        })
    }
}

/// Looks at the window up to `limits.change_looks` times, until it differs
/// from the snapshot `at` compares it with (see `glance`). Between two looks it sleeps
/// `limits.change_pause_millis` as a `wait` line does, so the person's
/// stop ends the waiting; with no pause it still looks at the stop key
/// before each look after the first. It acts on nothing and leaves the
/// snapshot and the handles behind its refs as they were.
fn after_batch(
    platform: &mut dyn Platform,
    at: &mut Looks<'_>,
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
        let last = looks + 1 == limits.change_looks;
        match waited.and_then(|()| at.look(platform, last)) {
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

/// Whether the window shows something else than `snapshot` lists, by reading
/// each element alone, where `glance` has no cheaper way: one of its
/// elements is gone, or is no longer what the snapshot would list it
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
/// An element that appeared since the snapshot, or one that said nothing
/// then, is seen only when a listed one changed with it, and a look costs a
/// request or two for each listed element, so it reads only those an
/// unfiltered snapshot prints with `most` (`limits.snapshot_elements`).
pub(super) fn differs(
    platform: &mut dyn Platform,
    snapshot: &Snapshot,
    most: usize,
) -> Result<bool, Error> {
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
        let mut now = Element::read(listed.id, listed.depth, now);
        // Read alone, a window says nothing of what is not in it.
        now.state.page_unread = listed.state.page_unread;
        now.state.page_withheld = listed.state.page_withheld;
        now.state.elements_unread = listed.state.elements_unread;
        if listed.state.columns_unread {
            // Read alone it has them, and nothing says that they changed.
            now.value.clone_from(&listed.value);
            now.state.columns_unread = true;
        }
        // Read alone, an element says nothing of what is or is not in it.
        now.state.rows_unread = listed.state.rows_unread;
        now.state.text_unread = listed.state.text_unread;
        if now != *listed {
            return Ok(true);
        }
    }
    Ok(false)
}
