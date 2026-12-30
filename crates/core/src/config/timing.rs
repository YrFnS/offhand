//! The `[timing]` settings: the per-step timing log of `offhand run`.
//!
//! The log is off unless a person turns it on. offhand writes no file that
//! was not asked for, and the log grows with every run, with nothing that
//! bounds it. What it holds stays on the machine and holds no text of the
//! screen, the model or the lines (see the binary's `step_log`), so turning
//! it on sends nothing anywhere and reads nothing more.

use std::path::PathBuf;

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimingLog {
    /// Whether `offhand run` appends how long each step took to `file`,
    /// one JSON object per line, with the tokens of a step whose replies
    /// named them.
    pub log: bool,
    /// The file the log goes to. A relative path is taken from the folder
    /// of the config file. Not empty.
    pub file: PathBuf,
}

impl Default for TimingLog {
    fn default() -> Self {
        Self {
            log: false,
            file: PathBuf::from("timing.jsonl"),
        }
    }
}

impl TimingLog {
    /// Fails when `file` names no file. The error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.file.as_os_str().is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                "timing.file must name a file",
            ));
        }
        Ok(())
    }
}
