//! The three ways a session may act.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode};

/// How actions reach the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Print the actions and post nothing.
    #[default]
    DryRun,
    /// Act on one bound app through accessibility actions.
    Background,
    /// Post real mouse and keyboard input.
    Drive,
}

impl Mode {
    /// The mode as it is written on the command line and in output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DryRun => "dry-run",
            Self::Background => "background",
            Self::Drive => "drive",
        }
    }
}

impl FromStr for Mode {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        match text {
            "dry-run" => Ok(Self::DryRun),
            "background" => Ok(Self::Background),
            "drive" => Ok(Self::Drive),
            other => Err(Error::new(
                ErrorCode::InvalidArgs,
                format!("unknown mode `{other}`; use dry-run, background or drive"),
            )),
        }
    }
}
