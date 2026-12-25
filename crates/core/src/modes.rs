//! The five ways a session may act, one of which acts on nothing but shows.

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
    /// Each line as `Background` where that can do it, and as `Drive` where
    /// it would answer `needs_drive`, as far as `drive.allow` lets it. On
    /// the agent's own desktop it is `Background`.
    Auto,
    /// Post real mouse and keyboard input.
    Drive,
    /// Point at what the person may do themselves, with shapes over their
    /// desktop. Every line that acts is refused (see `session::guide`).
    Guide,
}

impl Mode {
    /// The mode as it is written on the command line and in output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DryRun => "dry-run",
            Self::Background => "background",
            Self::Auto => "auto",
            Self::Drive => "drive",
            Self::Guide => "guide",
        }
    }
}

impl FromStr for Mode {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        match text {
            "dry-run" => Ok(Self::DryRun),
            "background" => Ok(Self::Background),
            "auto" => Ok(Self::Auto),
            "drive" => Ok(Self::Drive),
            "guide" => Ok(Self::Guide),
            other => Err(Error::new(
                ErrorCode::InvalidArgs,
                format!("unknown mode `{other}`; use dry-run, background, auto, drive or guide"),
            )),
        }
    }
}
