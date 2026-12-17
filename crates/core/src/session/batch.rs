//! A session: one window, one mode, its current snapshot, and batches.

use std::thread;
use std::time::Duration;

use super::admit::{admit, named_elements};
use super::{background, drive};
use crate::actions::Command;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Role, Snapshot};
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
pub struct Session {
    window: WindowHandle,
    mode: Mode,
    rules: RiskRules,
    scroll_amount: u32,
    /// The number of the current snapshot; 0 before the first one.
    number: u64,
    snapshot: Option<Snapshot>,
    /// The id of the element known to hold keyboard focus, which `type`
    /// and `key` act on. None when the session cannot tell.
    focus: Option<u32>,
    pause: Box<dyn FnMut(Duration)>,
}

impl Session {
    /// `scroll_amount` is how many notches a `scroll` with no amount turns.
    pub fn new(window: WindowHandle, mode: Mode, rules: RiskRules, scroll_amount: u32) -> Self {
        Self {
            window,
            mode,
            rules,
            scroll_amount,
            number: 0,
            snapshot: None,
            focus: None,
            pause: Box::new(thread::sleep),
        }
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
        self.focus = None;
        let tree = platform.snapshot(self.window)?;
        self.number += 1;
        let snapshot: &Snapshot = self.snapshot.insert(Snapshot::from_tree(tree));
        let focused = snapshot.elements().iter().find(|el| el.state.focused);
        self.focus = focused.map(|element| element.id);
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

    /// The one path from a command to the platform: the checks, then the
    /// mode.
    fn line(&mut self, platform: &mut dyn Platform, command: &Command) -> Result<(), Error> {
        let step = admit(
            command,
            self.snapshot.as_ref(),
            self.focus,
            &self.rules,
            self.scroll_amount,
        )?;
        let done = match self.mode {
            Mode::DryRun => Ok(()),
            Mode::Background => background::perform(platform, &step, &mut *self.pause),
            Mode::Drive => drive::perform(platform, &step, &mut *self.pause),
        };
        // A line that failed part-way may have moved focus anywhere.
        self.focus = if done.is_ok() {
            focus_after(command, self.focus, self.snapshot.as_ref())
        } else {
            None
        };
        done
    }
}

/// True for an element that text is typed into.
fn holds_text(snapshot: Option<&Snapshot>, id: u32) -> bool {
    let role = snapshot
        .and_then(|snapshot| snapshot.element(id))
        .map(|element| element.role);
    matches!(role, Some(Role::TextField | Role::Document))
}

/// Where keyboard focus is known to be once `command` has run. None when
/// the line may have moved it: the next `type` or `key` is then refused
/// until a `focus` or a new snapshot says where it is.
fn focus_after(command: &Command, before: Option<u32>, snapshot: Option<&Snapshot>) -> Option<u32> {
    match command {
        Command::Focus { element } => Some(*element),
        Command::Wait { .. } => before,
        // Plain text stays in the text field it is typed into. Enter or Tab
        // can leave it, and on any other control a typed character can
        // press it or jump elsewhere.
        Command::Type { text } if !text.chars().any(char::is_control) => {
            before.filter(|&id| holds_text(snapshot, id))
        }
        Command::Type { .. }
        | Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Set { .. }
        | Command::Key { .. }
        | Command::Open { .. }
        | Command::Confirm { .. } => None,
    }
}
