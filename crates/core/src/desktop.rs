//! The desktop a background session works on.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorCode};
use crate::modes::Mode;

/// Where the apps of a background session run. Core knows which of the two
/// it is and nothing of how a platform makes the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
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

    /// The desktop in the words a result states it in, after its mode.
    pub const fn named(self) -> &'static str {
        match self {
            Self::Person => "the person's desktop",
            Self::Own => "the agent's own desktop",
        }
    }

    /// One sentence for a run that is on the person's desktop though the
    /// agent's own was asked for, by the run or by the setting, so that it
    /// is not there without a word. None for a run on the desktop asked
    /// for, but in auto mode, which is background mode on the agent's own
    /// and says so. The arguments are `of_run`'s, which has refused the one
    /// case this does not speak of: a drive run that itself names the
    /// agent's own desktop.
    pub fn set_aside(
        chosen: Option<Self>,
        default: impl Into<Desktops>,
        mode: Mode,
    ) -> Option<&'static str> {
        match (chosen.map_or_else(|| default.into(), Desktops::from), mode) {
            (
                Desktops::Person,
                Mode::DryRun | Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive,
            )
            | (Desktops::Own | Desktops::Both, Mode::Background)
            | (Desktops::Both, Mode::Auto) => None,
            (Desktops::Own, Mode::Auto) => Some(
                "on the agent's own desktop auto mode is background mode: no real input reaches \
                 that desktop",
            ),
            (Desktops::Own | Desktops::Both, Mode::DryRun) => Some(
                "the agent's own desktop was asked for, and it is for background mode: a dry \
                 run acts on nothing, and what it reads is on the person's desktop",
            ),
            (Desktops::Own | Desktops::Both, Mode::Drive) => Some(
                "the agent's own desktop was asked for, and it is for background mode: drive \
                 mode runs on the person's desktop",
            ),
            (Desktops::Own | Desktops::Both, Mode::Guide) => Some(
                "the agent's own desktop was asked for, and guide mode shows the person things \
                 on theirs",
            ),
        }
    }

    /// The desktop of one run in `mode`: `chosen` when the run names one,
    /// held to the mode as `in_mode` says. A run that names none takes
    /// `default`, the `default_desktop` setting, which speaks of background
    /// and auto mode only: a drive run that names no desktop is on the
    /// person's. The setting `both` is for a server, and there
    /// `invalid_args`.
    pub fn of_run(
        chosen: Option<Self>,
        default: impl Into<Desktops>,
        mode: Mode,
    ) -> Result<Self, Error> {
        match (chosen, mode) {
            (
                Some(chosen),
                Mode::DryRun | Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive,
            ) => chosen.in_mode(mode),
            (None, Mode::Background | Mode::Auto) => match default.into() {
                Desktops::Person => Ok(Self::Person),
                Desktops::Own => Ok(Self::Own),
                Desktops::Both => Err(for_a_server()),
            },
            (None, Mode::DryRun | Mode::Guide | Mode::Drive) => Ok(Self::Person),
        }
    }

    /// The desktop a session in `mode` works on when this one was chosen.
    /// The agent's own desktop goes with background mode, which auto mode is
    /// there. A dry run acts on nothing, so there the choice changes nothing
    /// and the answer is the person's desktop. Drive mode posts real input,
    /// which reaches the person's desktop and no other: with it the agent's
    /// own desktop is `invalid_args`.
    pub fn in_mode(self, mode: Mode) -> Result<Self, Error> {
        match (self, mode) {
            (
                Self::Person,
                Mode::DryRun | Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive,
            )
            | (Self::Own, Mode::DryRun) => Ok(Self::Person),
            (Self::Own, Mode::Background | Mode::Auto) => Ok(Self::Own),
            (Self::Own, Mode::Drive) => Err(Error::new(
                ErrorCode::InvalidArgs,
                "the agent's own desktop goes with background mode only: drive mode posts real \
                 mouse and keyboard input, which reaches the person's desktop and no other. \
                 Choose --mode background, or --desktop person",
            )),
            (Self::Own, Mode::Guide) => Err(Error::new(
                ErrorCode::InvalidArgs,
                "guide mode shows the person things on their own desktop, and not on the agent's",
            )),
        }
    }
}

/// The desktops a server works on: one, or both at once with a session on
/// each. It is also the setting for a call that names none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Desktops {
    #[default]
    Person,
    Own,
    Both,
}

impl Desktops {
    /// The desktops as they are written on the command line, in the config
    /// and in the list of agents.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Person => Desktop::Person.as_str(),
            Self::Own => Desktop::Own.as_str(),
            Self::Both => "both",
        }
    }
}

impl From<Desktop> for Desktops {
    fn from(one: Desktop) -> Self {
        match one {
            Desktop::Person => Self::Person,
            Desktop::Own => Self::Own,
        }
    }
}

/// What a command that works on one desktop answers to `both`.
fn for_a_server() -> Error {
    Error::new(
        ErrorCode::InvalidArgs,
        "the desktop `both` is for `offhand mcp`, whose server works on the person's desktop and \
         on the agent's own at once; this command works on one: choose --desktop person or \
         --desktop own",
    )
}

/// Whether the person is shown the agent's own desktop while a session
/// works there: in a small watch window on their own. Core knows the answer
/// and nothing of how a platform makes that window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Yes,
    /// The person is to be shown it from the session's first `open` on: a
    /// server that has opened nothing yet has nothing to show them.
    AtFirstOpen,
    /// The setting `watch.show` or the run itself turned the watch window
    /// off.
    Off,
    /// The platform could not make the watch window, in its own words. The
    /// session goes on unseen: this is no rule under Safety.
    Failed(String),
    /// The watch window was there, and the platform, asked now, says the
    /// person is not shown the desktop (see `Platform::shown_to_person`).
    Lost,
}

impl Shown {
    /// What became of a watch window a platform was asked to make.
    pub fn made(result: Result<(), Error>) -> Self {
        match result {
            Ok(()) => Self::Yes,
            Err(error) => Self::Failed(error.message),
        }
    }

    /// One sentence for `status` and for a run's result.
    pub fn said(&self) -> String {
        match self {
            Self::Yes => "the person is shown this desktop in a watch window on theirs".to_owned(),
            Self::AtFirstOpen => "nothing was opened here yet: the person is shown this desktop, \
                                 in a watch window on theirs, from the first `open` on"
                .to_owned(),
            Self::Off => "the person is not shown this desktop: the watch window is turned off, \
                          by watch.show in the config or by --no-watch"
                .to_owned(),
            Self::Failed(why) => format!("the person is not shown this desktop: {why}"),
            Self::Lost => "the person is not shown this desktop: the watch window was there, is \
                           lost, and has not been put back"
                .to_owned(),
        }
    }

    /// What is true now of a desktop this was said of, given the platform's
    /// answer to `Platform::shown_to_person` at this moment. A watch window
    /// that was there is lost when the answer is no, and found again when
    /// it is yes. One that was turned off, never made or not made yet stays
    /// so, whatever the answer.
    #[must_use]
    pub fn now(self, shown: bool) -> Self {
        match (self, shown) {
            (Self::Yes | Self::Lost, true) => Self::Yes,
            (Self::Yes | Self::Lost, false) => Self::Lost,
            (kept @ (Self::AtFirstOpen | Self::Off | Self::Failed(_)), true | false) => kept,
        }
    }
}

impl FromStr for Desktop {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        match text {
            "person" => Ok(Self::Person),
            "own" => Ok(Self::Own),
            "both" => Err(for_a_server()),
            other => Err(Error::new(
                ErrorCode::InvalidArgs,
                format!(
                    "unknown desktop `{other}`; use person, for the person's desktop, or own, \
                     for the agent's own desktop; `offhand mcp` also takes both"
                ),
            )),
        }
    }
}
