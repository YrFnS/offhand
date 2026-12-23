//! A batch that opens an app and works in its window, sent before any
//! window was there.
//!
//! No caller can number an element of a window nobody has read, so until
//! lines could call one by name such a batch could only open the app. Now
//! the lines that need no window run first, then the window they brought is
//! waited for and becomes the session's, and the rest runs in it. A batch
//! with a number or a point in it is not split: it fails as a whole before
//! anything is opened, as it always did.

use std::time::Duration;

use super::batch::Session;
use super::change::Screen;
use super::names::numbers;
use super::point;
use super::result::{BatchResult, Stop};
use crate::actions::Command;
use crate::error::Error;
use crate::platform::{Platform, Window};

/// The rest between two looks for the window an `open` line brings.
const REST: Duration = Duration::from_millis(50);

/// Whether a session with no window runs `command`.
pub const fn needs_no_window(command: &Command) -> bool {
    match command {
        Command::Open { .. } | Command::Wait { .. } | Command::Confirm { .. } => true,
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
        | Command::WaitFor { .. }
        | Command::Named(_) => false,
    }
}

/// Whether `batch` finds what it acts on when it runs: a line calls its
/// element by name or waits for a text, and none names one, or a point, of
/// a window that was read before.
pub fn by_name(batch: &[Command]) -> bool {
    let looks = |line: &Command| matches!(line, Command::Named(_) | Command::WaitFor { .. });
    let shown = |line: &Command| !numbers(line).is_empty() || point::names_one(line);
    batch.iter().any(looks) && !batch.iter().any(shown)
}

impl Session {
    /// `run`, for a session that may have no window yet. When `batch` is
    /// `by_name`, the lines after the ones that need no window run in the
    /// one `window` gives, which is asked again until it gives one, for
    /// `limits.settle_most_millis`: an app is slow to show its window. The
    /// session has that window from then on. The result counts the lines of
    /// the whole batch.
    pub fn run_opening(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        batch: &[Command],
        window: &mut dyn FnMut(&mut dyn Platform) -> Result<Window, Error>,
    ) -> Result<BatchResult, Error> {
        if self.bound() || !by_name(batch) {
            return self.run(platform, snapshot, batch);
        }
        let ahead = batch.iter().take_while(|line| needs_no_window(line));
        let ahead = ahead.count();
        let (opening, rest) = batch.split_at(ahead);
        let opened = self.run(platform, snapshot, opening)?;
        if opened.stopped.is_some() {
            return Ok(BatchResult {
                dropped: opened.dropped + rest.len(),
                ..opened
            });
        }
        let ran = self
            .window_brought(platform, window)
            .and_then(|()| self.run(platform, self.number, rest));
        Ok(match ran {
            Ok(ran) => BatchResult {
                done: ahead + ran.done,
                stopped: ran.stopped.map(|stop| Stop {
                    line: ahead + stop.line,
                    ..stop
                }),
                began: opened.began || ran.began,
                // Nothing in the window had to be done, but it is new.
                screen: if ahead > 0 && ran.screen == Screen::Already {
                    Screen::NotLooked
                } else {
                    ran.screen
                },
                ..ran
            },
            // The lines before it ran, so the batch does not fail whole.
            Err(error) => BatchResult {
                stopped: Some(Stop {
                    line: ahead + 1,
                    error,
                }),
                dropped: rest.len() - 1,
                ..opened
            },
        })
    }

    /// Gives the session the window `window` finds, once it is there.
    fn window_brought(
        &mut self,
        platform: &mut dyn Platform,
        window: &mut dyn FnMut(&mut dyn Platform) -> Result<Window, Error>,
    ) -> Result<(), Error> {
        let most = (self.limits.settle_most_millis).min(self.limits.wait_millis);
        let until = self.now() + Duration::from_millis(most.into());
        loop {
            match window(platform) {
                Ok(found) => return self.bind(found.handle),
                Err(error) if self.now() >= until => return Err(error),
                Err(_) => self.rest(platform, REST)?,
            }
        }
    }
}
