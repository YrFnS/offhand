//! The floor under `limits.request_millis`.

use crate::error::{Error, ErrorCode};

/// The least it may be. UI Automation takes no timeout of 20 ms or less, so
/// nothing would be read on Windows; the rest is room for an app to answer.
const LEAST: u32 = 50;

/// Fails when `millis` is too short a time for any request.
pub(super) fn check(millis: u32) -> Result<(), Error> {
    if millis < LEAST {
        return Err(Error::new(
            ErrorCode::InvalidConfig,
            format!("limits.request_millis must be at least {LEAST}"),
        ));
    }
    Ok(())
}
