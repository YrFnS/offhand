//! A session with another beside it, on the other desktop of one server
//! (see `both`): what it answers when it is asked which of the two a call
//! is for, and what it tells the caller of where a window is.

use offhand_core::actions::Command;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Platform, Window};
use offhand_core::session::Side;
use offhand_core::text::fold;
use serde_json::{Map, Value};

use super::Holder;
use super::own::Own;
use crate::args::Pick;
use crate::observe::{fits, opened_as};

/// What is known of the other desktop when a call asks for a window on
/// this one. Nothing here names a window of the person's: that one is open
/// is all the caller is told.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum Other {
    /// Nobody looked there: the caller named the desktop, or no window.
    #[default]
    Unasked,
    HasOne,
    HasNone,
    /// Why nobody could look there.
    Unknown(String),
}

/// The desktop that `desktop` is not.
pub const fn other(desktop: Desktop) -> Desktop {
    match desktop {
        Desktop::Person => Desktop::Own,
        Desktop::Own => Desktop::Person,
    }
}

/// Whether `pick` names one of `windows`, or several.
pub(super) fn names_one(pick: &Pick, platform: &dyn Platform, windows: &[Window]) -> bool {
    let opened = opened_as(pick, platform, windows);
    let pick = opened.as_ref().unwrap_or(pick);
    windows.iter().any(|window| fits(pick, window))
}

impl Own {
    /// Notes what the `open` lines among those that `ran` started, by every
    /// name it may be asked for: the one that line gave, and the one its
    /// windows are listed under. An address does not name its browser, but
    /// that was started last.
    pub(super) fn notes(&mut self, ran: &[Command], platform: &dyn Platform) {
        for line in ran {
            if let (Desktop::Own, Command::Open { what }) = (self.desktop, line) {
                let started = [Some(what.as_str()), None].map(|what| platform.started(what));
                let listed = started.into_iter().flatten().map(|started| started.app);
                self.opens.extend(listed.chain([what.trim().to_owned()]));
            }
        }
    }

    /// Whether `pick` names an app that was opened there.
    fn opened(&self, pick: &Pick) -> bool {
        let is_it = |name: &String| self.opens.iter().any(|what| fold(what) == fold(name));
        matches!(pick, Pick::App(name) if is_it(name))
    }
}

impl Holder {
    /// Makes it one of the two sessions of a server on both desktops, or
    /// what answers for both where a call is for neither alone.
    #[must_use]
    pub fn on_side(mut self, side: Side) -> Self {
        (self.side, self.other) = (side, Some(Other::Unasked));
        self
    }

    /// Whether this server works on both desktops.
    pub const fn on_both(&self) -> bool {
        self.other.is_some()
    }

    /// Takes what is known of the `other` desktop for the call that comes,
    /// and how many `stops` there had been when that was read.
    pub fn begins(&mut self, other: Other, stops: usize) {
        self.other = Some(other);
        self.side.answers(stops);
    }

    /// Whether this session has a window or opened an app, so that a call
    /// that names no window can be for it.
    pub const fn in_use(&self) -> bool {
        self.bound.is_some() || !self.own.opens.is_empty()
    }

    /// Whether this session's desktop has a window that `pick` names, or an
    /// app opened there that may still show it. An error is what an
    /// `observe` here would answer. It reads the list of windows and
    /// nothing in one.
    pub fn has(&mut self, platform: &mut dyn Platform, pick: &Pick) -> Result<bool, Error> {
        self.look(platform);
        self.running()?;
        if let Err(gone) = self.still_there(platform) {
            if !self.bound.as_ref().is_some_and(|bound| bound.on_trial) {
                return Err(gone);
            }
            self.unbind();
        }
        let windows = platform.windows()?;
        if self.own.opened(pick) {
            return Ok(true);
        }
        if let (Desktop::Own, Pick::Keyboard) = (self.own.desktop, pick) {
            return Ok(!windows.is_empty());
        }
        Ok(names_one(pick, platform, &windows))
    }

    /// What an `observe` that found none of `windows` says when it asked for
    /// an app that `open` started here, or when nothing that `open` started
    /// shows a window: nobody is to open it again, or to take the person's
    /// copy for it.
    pub(super) fn starts(&self, pick: &Pick, windows: &[Window]) -> Option<&'static str> {
        let none = windows.is_empty() && !self.own.opens.is_empty();
        (self.on_both() && (none || self.own.opened(pick))).then_some(
            "; what `open` started on the agent's own desktop has no window there now. It may \
             still be starting: observe again, or with `desktop` `person` to read the person's \
             desktop",
        )
    }

    /// The error of a session whose window is gone. Asked before the
    /// windows are listed: a list is a new truth for every handle in it, so
    /// a new window that got the bound one's handle would pass for it from
    /// then on. What else the platform answers does not matter here.
    pub(super) fn still_there(&self, platform: &mut dyn Platform) -> Result<(), Error> {
        let Some(bound) = &self.bound else {
            return Ok(());
        };
        match platform.focused(bound.window.handle) {
            Err(gone) if gone.code == ErrorCode::StaleRef => Err(gone),
            Err(_) | Ok(_) => Ok(()),
        }
    }

    /// Looks at the stop key, so that a press made while no call ran is
    /// known to the session beside this one before that one runs a line.
    pub fn look(&mut self, platform: &mut dyn Platform) {
        let bound = self.bound.as_mut().map(|bound| &mut bound.session);
        if let Some(session) = bound.or(self.own.opening.as_mut()) {
            // A key that cannot be watched refuses this session's own next
            // line, and says so there.
            _ = session.may_act(platform);
        }
    }

    /// What `observe` says after the number of a snapshot: the desktop,
    /// and whether the other has such a window too. Nothing where the
    /// server has one desktop.
    pub fn found_on(&self) -> String {
        let Some(known) = &self.other else {
            return String::new();
        };
        let (here, there) = (self.own.desktop, other(self.own.desktop));
        let too = match known {
            Other::HasOne => format!(
                "; {} has one open too: `desktop` `{}` reads that",
                there.named(),
                there.as_str()
            ),
            Other::Unknown(_) if here == Desktop::Own => {
                format!("; whether {} has one too is not known", there.named())
            }
            Other::Unasked | Other::HasNone | Other::Unknown(_) => String::new(),
        };
        format!(" on {}{too}", here.named())
    }

    /// `found_on`, for the JSON form.
    pub fn found_on_as_json(&self, data: &mut Map<String, Value>) {
        if let Some(known) = &self.other {
            data.insert("desktop".to_owned(), self.own.desktop.as_str().into());
            if *known == Other::HasOne {
                let there = other(self.own.desktop).as_str();
                data.insert("also_on".to_owned(), there.into());
            }
        }
    }

    /// What an `observe` that found no window here says of the other
    /// desktop.
    pub(super) fn none_elsewhere(&self) -> String {
        let there = other(self.own.desktop);
        match &self.other {
            None | Some(Other::Unasked) => String::new(),
            Some(Other::HasNone) => format!("; {} has none either", there.named()),
            Some(Other::HasOne) => format!(
                "; {} has one: `desktop` `{}` reads that",
                there.named(),
                there.as_str()
            ),
            Some(Other::Unknown(why)) => {
                format!("; nobody could look on {}: {why}", there.named())
            }
        }
    }
}
