//! What ends a run whatever its model wants: the person at the machine, who
//! stopped or paused the session, or did not say yes to a line.

use super::step::End;
use crate::error::{Error, ErrorCode};
use crate::session::{BatchResult, Session};

/// Why the run ends when the person has stopped or paused the session.
/// The stop outranks the pause, as in the session.
pub(super) fn halted(session: &Session) -> Option<End> {
    if session.stopped() {
        Some(End::Stopped)
    } else if session.paused() {
        Some(End::Paused)
    } else {
        None
    }
}

/// What the session answered for a line that waited for the person's yes
/// and did not get it. None for a batch that met no such line.
pub(super) fn unanswered(result: &Result<BatchResult, Error>) -> Option<String> {
    let error = match result {
        Ok(result) => &result.stopped.as_ref()?.error,
        Err(error) => error,
    };
    match error.code {
        ErrorCode::NeedsConfirm => Some(error.message.clone()),
        ErrorCode::InvalidArgs
        | ErrorCode::InvalidCommand
        | ErrorCode::InvalidConfig
        | ErrorCode::Io
        | ErrorCode::NeedsDrive
        | ErrorCode::PermissionMissing
        | ErrorCode::Refused
        | ErrorCode::StaleRef
        | ErrorCode::Unsupported => None,
    }
}
