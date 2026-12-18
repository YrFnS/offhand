//! The desktop a background session works on.

use std::str::FromStr;

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::modes::Mode;

/// Where the apps of a background session run. Core knows which of the two
/// it is and nothing of how a platform makes the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Desktop {
    /// The person's desktop: the one their screen shows, with their
    /// pointer, their keyboard focus and their window in front.
    #[default]
    Person,
    /// The agent's own desktop: one the platform makes for the session,
    /// which the person's screen never shows. It has no pointer and no
    /// window in front, and it starts empty, so a session there opens an
    /// app before it has a window.
    Own,
}

impl Desktop {
    /// The desktop as it is written on the command line and in the config.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Own => "own",
        }
    }

    /// The desktop of one run in `mode`: `chosen` when the run names one,
    /// held to the mode as `in_mode` says. A run that names none takes
    /// `default`, the `default_desktop` setting, which speaks of background
    /// mode only: a drive run that names no desktop is on the person's.
    pub fn of_run(chosen: Option<Self>, default: Self, mode: Mode) -> Result<Self, Error> {
        match (chosen, mode) {
            (Some(chosen), Mode::DryRun | Mode::Background | Mode::Drive) => chosen.in_mode(mode),
            (None, Mode::Background) => Ok(default),
            (None, Mode::DryRun | Mode::Drive) => Ok(Self::Person),
        }
    }

    /// The desktop a session in `mode` works on when this one was chosen.
    /// The agent's own desktop goes with background mode. A dry run acts
    /// on nothing, so there the choice changes nothing and the answer is
    /// the person's desktop. Drive mode posts real input, which reaches the
    /// person's desktop and no other: with it the agent's own desktop is
    /// `invalid_args`.
    pub fn in_mode(self, mode: Mode) -> Result<Self, Error> {
        match (self, mode) {
            (Self::Person, Mode::DryRun | Mode::Background | Mode::Drive)
            | (Self::Own, Mode::DryRun) => Ok(Self::Person),
            (Self::Own, Mode::Background) => Ok(Self::Own),
            (Self::Own, Mode::Drive) => Err(Error::new(
                ErrorCode::InvalidArgs,
                "the agent's own desktop goes with background mode only: drive mode posts real \
                 mouse and keyboard input, which reaches the person's desktop and no other. \
                 Choose --mode background, or --desktop person",
            )),
        }
    }
}

impl FromStr for Desktop {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        match text {
            "person" => Ok(Self::Person),
            "own" => Ok(Self::Own),
            other => Err(Error::new(
                ErrorCode::InvalidArgs,
                format!(
                    "unknown desktop `{other}`; use person, for the person's desktop, or own, \
                     for the agent's own desktop"
                ),
            )),
        }
    }
}
