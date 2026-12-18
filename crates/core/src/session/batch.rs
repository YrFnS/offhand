//! A session: one window, one mode, its current snapshot, and batches.

use std::thread;
use std::time::Duration;

use super::admit::{admit, named_elements};
use super::ask::Asking;
use super::{background, drive, limits};
use crate::actions::Command;
use crate::config::{Actions, Limits, Safety};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Snapshot;
use crate::platform::{Platform, WindowHandle};
use crate::safety::RiskRules;

/// What became of a batch that was allowed to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchResult {
    /// How many lines ran, counted from the first. In dry-run: how many
    /// passed every check and would run.
    pub done: usize,
    /// The line that stopped the batch. None when every line ran.
    pub stopped: Option<Stop>,
    /// How many lines after the stopping one were dropped unrun.
    pub dropped: usize,
}

/// The line a batch stopped at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// The line's place in the batch; the first line is 1.
    pub line: usize,
    pub error: Error,
}

/// One window driven in one mode. The caller keeps the platform and lends
/// it to each call.
///
/// In background and drive mode, a line the safety gate stops is put to
/// the person at the machine through `Platform::confirm`, and runs only on
/// their yes: that line, that once. A dry run asks nobody.
pub struct Session {
    window: WindowHandle,
    mode: Mode,
    rules: RiskRules,
    limits: Limits,
    actions: Actions,
    /// The number of the current snapshot; 0 before the first one.
    number: u64,
    snapshot: Option<Snapshot>,
    /// How many lines the session has taken up, whatever became of them.
    lines: usize,
    asking: Asking,
    pause: Box<dyn FnMut(Duration)>,
}

impl Session {
    /// `limits` bounds what one line and the whole session may ask for, and
    /// `actions` fills in what a line leaves open. The person at the machine
    /// is asked as the default `[safety]` settings say; `with_confirmation`
    /// takes the configured ones.
    pub fn new(
        window: WindowHandle,
        mode: Mode,
        rules: RiskRules,
        limits: Limits,
        actions: Actions,
    ) -> Self {
        Self {
            window,
            mode,
            rules,
            limits,
            actions,
            number: 0,
            snapshot: None,
            lines: 0,
            asking: Asking::from_settings(&Safety::default()),
            pause: Box::new(thread::sleep),
        }
    }

    /// Takes from `safety` how long a question to the person at the machine
    /// waits and how much of the caller's and the screen's text it shows.
    #[must_use]
    pub fn with_confirmation(mut self, safety: &Safety) -> Self {
        self.asking = Asking::from_settings(safety);
        self
    }

    /// Replaces the sleep behind `wait`, so a test takes no real time.
    #[must_use]
    pub fn with_pause(mut self, pause: impl FnMut(Duration) + 'static) -> Self {
        self.pause = Box::new(pause);
        self
    }

    /// Reads the window's tree into a new current snapshot and returns it
    /// with its number; the first is 1. Refs to an older snapshot are
    /// stale from here on, and after a failure no snapshot is current.
    pub fn observe(&mut self, platform: &mut dyn Platform) -> Result<(u64, &Snapshot), Error> {
        // The platform ends the old handles' life with this call.
        self.snapshot = None;
        let tree = platform.snapshot(self.window)?;
        self.number += 1;
        let snapshot: &Snapshot = self.snapshot.insert(Snapshot::from_tree(tree));
        Ok((self.number, snapshot))
    }

    /// Runs `batch` in order against snapshot number `snapshot`; pass 0
    /// before the first `observe`. The first line that fails or is refused
    /// stops the batch and drops the rest.
    ///
    /// Fails as a whole with `stale_ref`, before any line runs, when
    /// `snapshot` is not the current number, or when a line names an
    /// element and no snapshot is current.
    pub fn run(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        batch: &[Command],
    ) -> Result<BatchResult, Error> {
        if snapshot != self.number {
            return Err(Error::new(
                ErrorCode::StaleRef,
                format!(
                    "snapshot {snapshot} is not the current one ({}); observe again",
                    self.number
                ),
            ));
        }
        let names_an_element = |command: &Command| !named_elements(command).is_empty();
        if self.snapshot.is_none() && batch.iter().any(names_an_element) {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "the batch names an element and no snapshot is current; observe first",
            ));
        }
        for (index, command) in batch.iter().enumerate() {
            if let Err(error) = self.line(platform, command) {
                return Ok(BatchResult {
                    done: index,
                    stopped: Some(Stop {
                        line: index + 1,
                        error,
                    }),
                    dropped: batch.len() - index - 1,
                });
            }
        }
        Ok(BatchResult {
            done: batch.len(),
            stopped: None,
            dropped: 0,
        })
    }

    /// The one path from a command to the platform: the limits, the
    /// checks, then the mode.
    fn line(&mut self, platform: &mut dyn Platform, command: &Command) -> Result<(), Error> {
        if self.lines >= self.limits.session_lines {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "the session has taken up the {} lines limits.session_lines allows; start a new session",
                    self.limits.session_lines
                ),
            ));
        }
        self.lines += 1;
        limits::check(command, &self.limits)?;
        let step = admit(
            platform,
            self.window,
            self.snapshot.as_ref(),
            command,
            &self.rules,
            self.actions.scroll_amount,
            match self.mode {
                Mode::DryRun => None,
                Mode::Background | Mode::Drive => Some(self.asking),
            },
        )?;
        match self.mode {
            Mode::DryRun => Ok(()),
            Mode::Background => background::perform(platform, &step, &mut *self.pause),
            Mode::Drive => drive::perform(platform, &step, &mut *self.pause),
        }
    }
}
