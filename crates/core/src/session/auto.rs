//! Auto mode: each line runs as in background mode where that can do it,
//! and as in drive mode where it would answer `needs_drive`.
//!
//! The way of a line is chosen before the line is checked and before
//! anything is done, from the line and one fresh look at the element it
//! names. From there on it is a line of the mode that was chosen, checked
//! and run by the code of that mode and by every rule of it. So a line goes
//! one way only: one that was sent behind and failed is not tried again
//! with real input.
//!
//! `drive.allow` says whether a line may go the way of drive mode. `ask`
//! puts one question to the person, which is not the safety gate's: the
//! gate judges and asks after it, line by line, as in drive mode.
//!
//! The person's own mouse or keyboard pauses real input, and every other
//! line that could take either from them. That is `focus`, and any line that
//! acts on the session's window while it is in front: there an app can
//! answer a press, a choice or a new value with a dialog, an open list or
//! the next field, and the person's keys go to that. A line that acts while
//! another window is in front touches neither, so it goes on during a
//! pause, as in background mode.
//!
//! Their input is watched from the first line of a batch that takes real
//! input to the end of the batch, also while a line runs behind. Before such
//! a line nobody is watched, as in background mode.

use super::admit::{admit, enabled};
use super::ask;
use super::background::{needs_drive, plain_click};
use super::batch::Session;
use super::change;
use super::drive::{middle, no_place};
use super::fresh;
use super::front;
use super::names::named_elements;
use super::own_desktop::no_window;
use super::point::Frame;
use super::result::Way;
use super::window;
use crate::actions::{Command, Target, WindowChange};
use crate::config::Allow;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Element;
use crate::platform::Platform;

/// Whether an auto session may use the person's own mouse and keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealInput {
    /// `drive.allow` is `always`.
    Always,
    /// `drive.allow` is `ask`, and nobody was asked yet.
    Ask,
    /// The person said yes, for this session.
    Yes,
    /// `drive.allow` is `never`.
    Never,
    /// The person was asked and did not say yes, for this reason. They are
    /// not asked again in this session.
    No(String),
}

impl From<Allow> for RealInput {
    fn from(allow: Allow) -> Self {
        match allow {
            Allow::Always => Self::Always,
            Allow::Ask => Self::Ask,
            Allow::Never => Self::Never,
        }
    }
}

impl RealInput {
    /// Every word `word` gives.
    pub const WORDS: [&str; 3] = ["allowed", "asked", "refused"];

    /// Whether it is allowed, asked for first, or refused, in one word.
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Always | Self::Yes => "allowed",
            Self::Ask => "asked",
            Self::Never | Self::No(_) => "refused",
        }
    }

    /// The same in words for `status`, and who says so.
    pub fn said(&self) -> String {
        match self {
            Self::Always => "allowed (drive.allow = \"always\")".to_owned(),
            Self::Ask => "asked for: the person is asked once, before the first line that needs \
                          it (drive.allow = \"ask\")"
                .to_owned(),
            Self::Yes => "allowed by the person until this session ends".to_owned(),
            Self::Never => "refused (drive.allow = \"never\")".to_owned(),
            Self::No(why) => format!("refused until this session ends: {why}"),
        }
    }

    /// Why no line may take it. None while one may, or may be asked for.
    fn refusal(&self) -> Option<&str> {
        match self {
            Self::Always | Self::Ask | Self::Yes => None,
            Self::Never => Some("the person's setting drive.allow = \"never\" keeps it off"),
            Self::No(why) => Some(why),
        }
    }
}

/// Why background mode answers `command` on the person's desktop with
/// `needs_drive`, or None when it does not. `read` reads the element of a
/// number as it is now. It says what `background::perform`, `choose::offered`
/// and `window::background` say, in their words: a test holds it to them.
fn beyond_background(
    command: &Command,
    read: &mut dyn FnMut(u32) -> Result<Element, Error>,
) -> Result<Option<&'static str>, Error> {
    Ok(match command {
        Command::Click {
            target: Target::Point { .. },
            ..
        }
        | Command::Scroll {
            target: Some(Target::Point { .. }),
            ..
        } => Some("only the pointer reaches a point"),
        Command::Click {
            target: Target::Element(id),
            button,
            double,
            modifiers,
        } => {
            if !plain_click(*button, *double, *modifiers) {
                Some("only a plain left click is a press")
            } else if !read(*id)?.capabilities.press {
                Some("the element has no press action")
            } else {
                None
            }
        }
        Command::Scroll {
            target: Some(Target::Element(id)),
            ..
        } => (!read(*id)?.capabilities.scroll).then_some("the element has no scroll action"),
        Command::Scroll { target: None, .. } => Some("a scroll with no element"),
        Command::Set { element, .. } => match read(*element)? {
            field if field.capabilities.typed => Some("only the keyboard sets it"),
            list if list.lists_when_open() => Some("only a click opens the list"),
            _ => None,
        },
        Command::Move { .. } => Some("`move` moves the pointer"),
        Command::Drag { .. } => Some("`drag` moves the pointer"),
        Command::Type { .. } => Some("`type` uses the keyboard"),
        Command::Key { .. } => Some("`key` uses the keyboard"),
        Command::Window {
            change: WindowChange::Front,
        } => Some("`window front` takes the window in front and the keyboard"),
        Command::Window {
            change:
                WindowChange::Move { .. }
                | WindowChange::Resize { .. }
                | WindowChange::Minimize
                | WindowChange::Maximize
                | WindowChange::Restore,
        } => Some("a `window` line changes what the person sees on their desktop"),
        Command::Open { .. } => Some("what `open` opens comes to the front and takes the keyboard"),
        // `names` has given a line that names its element the number of it.
        Command::Named(_)
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => None,
    })
}

/// How `command` acted in an auto session that ran it in `mode`.
pub(super) const fn way(mode: Mode, command: &Command) -> Way {
    match (mode, command) {
        (Mode::DryRun | Mode::Background, _) => Way::Behind,
        (Mode::Auto | Mode::Drive, Command::Open { .. } | Command::Window { .. }) => Way::Screen,
        (
            Mode::Auto | Mode::Drive,
            Command::Click { .. }
            | Command::Move { .. }
            | Command::Drag { .. }
            | Command::Scroll { .. }
            | Command::Type { .. }
            | Command::Set { .. }
            | Command::Key { .. }
            | Command::Focus { .. }
            | Command::State { .. }
            | Command::Wait { .. }
            | Command::WaitFor { .. }
            | Command::Confirm { .. }
            | Command::Named(_),
        ) => Way::Real,
    }
}

impl Session {
    /// Whether an auto session may use the person's own mouse and keyboard.
    /// None in every other mode, which has one answer for its whole life.
    pub const fn real_input(&self) -> Option<&RealInput> {
        match self.mode {
            Mode::DryRun | Mode::Background | Mode::Drive => None,
            Mode::Auto => Some(&self.real),
        }
    }

    /// The mode `command` runs in: the session's own, and in auto mode
    /// background or drive. A line for drive mode is `needs_drive` where the
    /// setting or the person said no, before anybody is asked about it, and
    /// `refused` while their own mouse or keyboard has paused it. With `ask`,
    /// this is where they are asked, once, and only about a line that would
    /// run with their yes.
    pub(super) fn mode_of(
        &mut self,
        platform: &mut dyn Platform,
        command: &Command,
    ) -> Result<Mode, Error> {
        match self.mode {
            Mode::DryRun | Mode::Background | Mode::Drive => return Ok(self.mode),
            Mode::Auto => {}
        }
        let snapshot = self.live();
        let mut read = |id| fresh::named(platform, snapshot, id).map(|spot| spot.element);
        let Some(why) = beyond_background(command, &mut read)? else {
            if change::acts(command) {
                self.keeps_off(platform, command)?;
            }
            return Ok(Mode::Background);
        };
        if self.real == RealInput::Ask {
            self.person.begins(platform)?;
            self.would_run(platform, command)?;
            self.real = match ask::real_input(platform, self.asking) {
                Ok(()) => RealInput::Yes,
                Err(why) => RealInput::No(why),
            };
            // They may have stopped the session instead of answering.
            self.stop_key.check(platform)?;
        }
        if let Some(no) = self.real.refusal() {
            let mut error = needs_drive(Desktop::Person, why);
            let told = format!(". Real input would do it, and {no}. {}", ask::WHAT_TO_DO);
            error.message.push_str(&told);
            return Err(error);
        }
        self.person.begins(platform)?;
        Ok(Mode::Drive)
    }

    /// `refused` during a pause for a line that acts behind and could take
    /// the mouse or the keyboard from the person all the same.
    pub(super) fn keeps_off(
        &mut self,
        platform: &mut dyn Platform,
        command: &Command,
    ) -> Result<(), Error> {
        self.person.last_look(platform);
        let Err(paused) = self.person.refuses() else {
            return Ok(());
        };
        if matches!(command, Command::Focus { .. }) {
            return Err(paused);
        }
        match front::check(platform, self.window.ok_or_else(no_window)?, (&[], 0)) {
            Ok(_) => Err(paused),
            Err(behind) if behind.code == ErrorCode::Refused => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Fails as the real input of `command` would before its first event:
    /// nobody is asked for the mouse and the keyboard for a line that cannot
    /// run. A line the gate stops is one that could, and the gate asks after
    /// this.
    fn would_run(&self, platform: &mut dyn Platform, command: &Command) -> Result<(), Error> {
        let snapshot = self.live();
        let frame = Frame {
            mode: Mode::Drive,
            ..self.frame()
        };
        let amounts = (self.actions.scroll_amount, &self.limits);
        match admit(
            platform,
            frame,
            snapshot,
            command,
            &self.rules,
            amounts,
            None,
        ) {
            Err(error) if error.code != ErrorCode::NeedsConfirm => return Err(error),
            Ok(_) | Err(_) => {}
        }
        // Neither goes to the window in front.
        if let Command::Window { change } = command {
            let on = (self.window.ok_or_else(no_window)?, Desktop::Person);
            return window::askable(platform, on, *change).map(drop);
        }
        if matches!(command, Command::Open { .. }) {
            return Ok(());
        }
        if matches!(command, Command::Scroll { target: None, .. }) {
            return Err(no_place());
        }
        let mut aims = Vec::new();
        for id in named_elements(command) {
            let spot = fresh::named(platform, snapshot, id)?;
            enabled(&spot.element)?;
            // `fill` clicks nothing: such a field needs no place on screen.
            let filled = matches!(command, Command::Set { .. }) && spot.element.capabilities.typed;
            if !filled {
                aims.push(middle(&spot)?);
            }
        }
        front::check(platform, self.window.ok_or_else(no_window)?, (&aims, 0)).map(drop)
    }

    /// Whether `error` is owed to the pause, for a caller that says how one
    /// is lifted: in drive mode whatever a paused session answers, and in
    /// auto mode, where other lines go on, only what the pause refused.
    pub fn held_by_pause(&self, error: &Error) -> bool {
        match self.mode {
            Mode::DryRun | Mode::Background | Mode::Drive => self.paused(),
            Mode::Auto => self.person.is(error),
        }
    }
}
