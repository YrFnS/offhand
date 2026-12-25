//! The person's clipboard, which one agent at a time has lent (see
//! `session::clipboard`). `clipboard.lock` is locked for as long.

use std::fs::File;

use super::lock::locked;
use super::seat::Seat;
use crate::error::{Error, ErrorCode};

impl Seat {
    /// Keeps the clipboard from every other session of the list until the file
    /// is dropped. `refused` while one has it.
    pub fn has_the_clipboard(&self) -> Result<File, Error> {
        let files = self.0.held.files()?;
        let lock = locked(files, &files.folder().join("clipboard.lock"))?;
        lock.ok_or_else(|| {
            Error::new(
                ErrorCode::Refused,
                "another agent uses the clipboard now, and what the person had there comes back \
                 when its call ends, so nothing was changed; run the lines again in a moment",
            )
        })
    }
}
