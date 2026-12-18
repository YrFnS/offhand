//! What the person at the machine said to a question.

/// The outcome of `Platform::confirm`. Only `Yes` lets anything run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    /// The person said no, or closed the question without answering.
    No,
    /// Nobody answered before the deadline.
    TimedOut,
}
