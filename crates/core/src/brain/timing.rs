//! How long each part of a step took, as the loop measures it on the
//! session's clock (see `Session::now`), and how many tokens its replies
//! cost, where the model's service counted them. Nothing here holds a text
//! of the screen, the model or the lines.
//!
//! Every look at the window is counted once. The look before a reply is
//! that step's `observe`. The look after a `done` is the `observe` of the
//! step after it when the task goes on; when the task ends there, or a
//! limit, a stop or a pause ends it after a look, that look is the run's
//! `last_look` (see `Ended`).

use std::time::Duration;

use super::step::End;

/// The tokens that replies cost, as the model's service counted them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tokens {
    /// What the model was sent, with what its service kept of an earlier
    /// request.
    pub input: u64,
    /// What the model wrote, its thinking among it where its service
    /// counts that.
    pub output: u64,
}

impl Tokens {
    /// These and `more` together.
    #[must_use]
    pub const fn and(self, more: Self) -> Self {
        Self {
            input: self.input.saturating_add(more.input),
            output: self.output.saturating_add(more.output),
        }
    }
}

/// The parts of one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timing {
    /// The look at the window the model was shown.
    pub observe: Duration,
    /// The part of the model's reply time spent on the way to the model
    /// and back. None for a model with no way to go, such as `Scripted`,
    /// which is in this process: absent, which is not zero.
    pub transport: Option<Duration>,
    /// The rest of the model's reply time, the pauses before it was asked
    /// again and what it was asked in vain included. For `Scripted`, the read of
    /// its next reply.
    pub inference: Duration,
    /// Running the reply's lines through the session, without the look
    /// after them. None when the reply sent no lines: one that nothing of
    /// ran, a `done` and a `fail`.
    pub dispatch: Option<Duration>,
    /// The look the session took for a change once those lines had run
    /// (see `Session::responded`). None when it did not look.
    pub response: Option<Duration>,
    /// What the step's replies cost (see `Model::tokens`). None when the
    /// model's service named no counts for one of them: absent, which is
    /// not zero.
    pub tokens: Option<Tokens>,
}

impl Timing {
    /// A step that looked for `observe` and was replied to in `replied`,
    /// of which `transport` went on the way, for `tokens`.
    pub(super) fn replied(
        observe: Duration,
        replied: Duration,
        transport: Option<Duration>,
        tokens: Option<Tokens>,
    ) -> Self {
        let inference = transport.map_or(replied, |way| replied.saturating_sub(way));
        Self {
            observe,
            transport,
            inference,
            dispatch: None,
            response: None,
            tokens,
        }
    }

    /// The same step, whose lines took `ran` on the session, of which
    /// `response` was the look for a change after them.
    pub(super) fn ran(self, ran: Duration, response: Option<Duration>) -> Self {
        Self {
            dispatch: Some(ran.saturating_sub(response.unwrap_or_default())),
            response,
            ..self
        }
    }
}

/// Why a task ended, and the look that no step used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub end: End,
    /// How long the last look took when no reply followed it: the look that
    /// held a `done`, or the one after which a limit, a stop or a pause
    /// ended the task, or after which the model gave no reply. None when
    /// the task ended inside a step that used its look.
    pub last_look: Option<Duration>,
}
