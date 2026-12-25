//! What a run tells of itself: each reply of the model with what became of
//! it, and why the task ended. The loop that makes them is `task`.

use super::model::ModelError;
use super::timing::Timing;
use crate::actions::Command;
use crate::error::Error;
use crate::session::BatchResult;

/// One reply of the model, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The reply, as the model gave it.
    pub said: String,
    /// Whether no model was asked: the task is one plain command, and `said`
    /// is its line (see `plain`).
    pub plain: bool,
    pub took: Took,
    /// Whether a picture of the window went to the model with the turn.
    pub pictured: bool,
    /// How long each part of the step took.
    pub timing: Timing,
}

/// What became of a reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Took {
    /// Nothing ran, for this reason, which the model was told.
    Nothing(String),
    /// Its lines went to the session as one batch, which answered.
    Lines {
        lines: Vec<Command>,
        answer: Result<BatchResult, Error>,
    },
    /// It said `done` for this reason, and what the fresh look found.
    Done { reason: String, check: Check },
    /// It said `fail` for this reason.
    Fail(String),
}

/// What the look after a `done` found, held against the look the model
/// said it of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// Both read the window, and it read the same: the task is done.
    Same,
    /// Both read the window, and nothing changed but the few texts the
    /// model had been told of and said `done` of again: a clock, a progress
    /// bar (see `changing`). The task is done.
    Ticking,
    /// Both read the window, and it read otherwise: `done` was said of a
    /// window that is no more.
    Changed,
    /// One of the two could not read the window, so nothing holds `done`.
    Unread,
}

/// Why a task ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The model said `done`, with this reason, of a window that read the
    /// same on a fresh look, but for a text that never holds still. Or the
    /// task was one plain command, and its line ran.
    Done(String),
    /// The model said `fail`, with this reason.
    Failed(String),
    /// It took the replies `run.max_steps` allows.
    Steps,
    /// It took the time `run.max_millis` allows.
    Time,
    /// `run.no_progress_turns` turns in a row made no progress.
    NoProgress,
    /// More replies in a row than `run.ask_again` allows ran nothing.
    NoCommand,
    /// A line waited for the person's yes and did not get it: what the
    /// session answered for that line.
    NeedsConfirm(String),
    /// The person at the machine stopped the session.
    Stopped,
    /// The person's own mouse or keyboard paused the session.
    Paused,
    /// The model gave no reply.
    Model(ModelError),
}
