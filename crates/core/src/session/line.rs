//! One line of a batch: the one path from a command to the platform.

use super::admit::{Step, admit};
use super::batch::Session;
use super::cut::Sent;
use super::names::named_elements;
use super::point::Frame;
use super::result::Way;
use super::{auto, background, change, drive, guide, hold, limits, own_input};
use crate::actions::{Command, Hold};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::Platform;

/// What the lines of a batch did so far.
#[derive(Default)]
pub(super) struct Did {
    /// Whether one got as far as acting (see `BatchResult::began`).
    pub began: bool,
    /// How each acted, in auto mode (see `BatchResult::ways`).
    pub ways: Vec<(usize, Way)>,
    /// How many lines were looked up, and the elements those act on: one a
    /// line calls by name under the number it was found with.
    pub looked_up: usize,
    pub named: Vec<u32>,
}

impl Session {
    /// Runs line `number` of a batch, the first being 1: the limits, the
    /// mode it runs in, the checks, then that mode. True when the checks
    /// found nothing left to do: the element already is as the line asks.
    /// `did` is told when a line that acts passed its checks, whatever
    /// became of it then, and how it acted once it has run or was cut short.
    pub(super) fn line(
        &mut self,
        platform: &mut dyn Platform,
        (number, command): (usize, &Command),
        did: &mut Did,
    ) -> Result<bool, Error> {
        let most = self.limits.session_lines;
        if !self.stop_key.side.takes_line(most) {
            let why = format!("the session has taken up the {most} lines limits.session_lines");
            let why = why + " allows; start a new session";
            return Err(Error::new(ErrorCode::Refused, why));
        }
        guide::held_to_guide(self.mode, command)?;
        limits::check(command, &self.limits)?;
        hold::leaves(self.stop_key.key(), command)?;
        let command = self.looked_up(platform, command)?;
        did.looked_up += 1;
        let Some(command) = command else {
            return Ok(false);
        };
        let command = &*command;
        did.named.extend(named_elements(command));
        if guide::draws(command) {
            self.guides(platform, command)?;
            return Ok(false);
        }
        self.marks_line(platform, number, command)?;
        let closing = self.closing(platform, command)?;
        let chars = self.limits.snapshot_text_chars;
        let uploading = self.uploading(platform, command)?;
        let judged = match (&closing, &uploading) {
            (Some(closing), _) => Some(closing.decision(chars)),
            (None, Some(uploading)) => Some(uploading.decision(chars)),
            (None, None) => self.whose(platform, command)?,
        };
        // From here on the line is one of this mode, which auto mode has
        // chosen for it.
        let mode = self.mode_of(platform, command)?;
        let holds = self.person.down.any();
        // Nobody is asked while something is held, as in a dry run.
        let asks = if holds { Mode::DryRun } else { mode };
        let frame = Frame {
            mode,
            ..self.frame()
        };
        let drives = match mode {
            Mode::DryRun | Mode::Guide | Mode::Background => false,
            Mode::Auto | Mode::Drive => true,
        };
        // Before the element is read, so a dialog that opens in between is
        // one the keyboard was not in.
        let typed_in = match (command, self.window) {
            (
                Command::Type { .. } | Command::Key { .. } | Command::Hold { what: Hold::Key(_) },
                Some(window),
            ) if drives => Some(platform.keyboard_in(window)?),
            _ => None,
        };
        let step = admit(
            platform,
            frame,
            self.live(),
            command,
            &self.rules,
            (
                self.actions.scroll_amount,
                &self.limits,
                (closing.as_ref(), uploading.as_ref(), judged),
            ),
            match asks {
                Mode::DryRun => None,
                Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                    Some(self.asking.clone())
                }
            },
        )
        .map_err(|error| if holds { hold::unasked(error) } else { error })?;
        let already = matches!(step, Step::Already);
        if mode == Mode::DryRun {
            return Ok(already);
        }
        // A second look, between the checks and the act: `admit` can last
        // as long as a question to the person stays open, and they may have
        // stopped the session meanwhile, whatever the question was told.
        // A yes that a stop overtook counts for nothing, later too.
        self.stop_key
            .check(platform)
            .inspect_err(|_| self.asking.forget())?;
        let acts = change::acts(command) && !already;
        // Nor may a window that came in front meanwhile be acted on in a
        // pause (see `auto`).
        if acts && !drives && self.mode == Mode::Auto {
            self.keeps_off(platform, command)?;
        }
        if let Some(closing) = &closing {
            self.unworked(platform, closing)?;
        }
        (did.began, self.stirred) = (did.began | acts, self.stirred | acts);
        self.reshaping(mode, &step);
        let opened = if let Step::Open(target) = &step {
            self.opens(platform, mode, target)
        } else {
            None
        };
        self.before_copy(platform, mode, command)?;
        let field = super::took::Given::before(platform, self.window, &step)?;
        (self.person.posted, self.person.sent) = (false, Sent::default());
        let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
        let (limits, person, window) = (&self.limits, &mut self.person, self.window);
        let (snapshot, rules) = (self.later.as_ref().or(self.snapshot.as_ref()), &self.rules);
        let mut go = super::rejudge::again(frame, snapshot, rules, self.asking.clone());
        let performed = if drives {
            let given = (limits, rules, stop_key, person);
            drive::perform(platform, window, (&step, typed_in), given, sleep, &mut go)
        } else {
            let (on, again) = ((self.window, self.desktop), &mut go);
            let posting = super::own_post::Posting {
                rules,
                speed: person.pointer_speed(),
                again,
                snapshot,
            };
            background::perform(platform, &step, limits, on, stop_key, sleep, posting)
        };
        drop(go);
        let performed = match (performed, &field) {
            (Ok(()), Some(field)) => field.took(platform, &mut self.stop_key, &mut *self.pause),
            (performed, _) => performed,
        };
        // Once the mode has looked whether the person took over.
        let performed = if let Step::Clipboard(does) = &step {
            performed.and_then(|()| self.clipboard(platform, (number, does, mode)))
        } else {
            performed
        };
        let told = acts || matches!(step, Step::Clipboard(_));
        if told && self.real_input().is_some() {
            let way = match &performed {
                Ok(()) => Some(auto::way(mode, command)),
                Err(_) => self.person.posted.then_some(Way::Begun),
            };
            did.ways.extend(way.map(|way| (number, way)));
        }
        // Also when it was cut short: the copy went out.
        if performed.is_ok() || self.person.posted {
            self.after_keys(platform, command);
        }
        performed?;
        self.has_opened(opened);
        self.typing = own_input::target_after(self.desktop, command, self.typing);
        Ok(already)
    }
}
