//! What a batch reports once it has run.

use super::change::Screen;
use crate::error::Error;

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
    /// Whether a line passed its checks and went on to act. When that is
    /// the line the batch stopped at, it may have acted before it failed.
    pub began: bool,
    /// Whether the window changed after the lines that ran. Never a
    /// failure: a batch whose lines all ran reports them as done.
    pub screen: Screen,
}

/// The line a batch stopped at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// The line's place in the batch; the first line is 1.
    pub line: usize,
    pub error: Error,
}
