//! `clipboard` lines: the person's clipboard, lent to one batch.
//!
//! What is on the clipboard is the person's. So a batch with a `clipboard`
//! line has it taken aside before the first line that changes it, and put
//! back when the batch ends, however it ends. The platform puts it back even
//! when the program stops in the middle. What the platform cannot put back
//! whole is not touched: the line is `refused`.
//!
//! 1. What changes it. `clipboard set` and `clipboard clear`, and in a batch
//!    with a `clipboard` line also a key that copies (`copies`): then what the
//!    app copied is read by `clipboard get`, and the person's own comes back.
//!    A batch without such a line copies as it always did.
//! 2. When it is put back. An app takes what a paste gives it a moment after
//!    the key, and one that came late would paste the person's own text into
//!    its window. So the end of the batch waits until `drive.clipboard_millis`
//!    have passed since the last paste. What the person put there themselves
//!    meanwhile, which their input shows, stays.
//! 3. Who may read it. `clipboard get` reads unasked what a line of the same
//!    batch put there or copied by key. Anything else is the person's, and may
//!    be a secret, so they are asked, and a yes counts for what was there when
//!    they were asked. What its app marks as nothing to be read, as password
//!    managers do, is `refused` with no question.
//! 4. Which mode. A `get` changes nothing and runs in every mode. The other two
//!    change what is the person's, so background mode answers `needs_drive`,
//!    on the agent's own desktop too, whose clipboard is the person's.
//!
//! One agent has it lent at a time: of two, the later would take what the
//! earlier put there for the person's own, and give that back.
//!
//! The paste itself is a key like any other: it goes through the safety gate,
//! which asks before a paste into a password field.

use std::fs::File;
use std::time::Duration;

use super::batch::Session;
use super::result::{BatchResult, Clips};
use crate::actions::{Clip, Command, Hold, KeyPress};
use crate::agents::Seat;
use crate::config::{Drive, Limits};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{Clipboard, PersonWatch, Platform};
use crate::safety::{Decision, copies, pastes};
use crate::text::shorten;

/// The rest between two looks for what a key copied.
const REST: Duration = Duration::from_millis(20);

/// How the clipboard is lent to the batch that runs.
#[derive(Debug, Default)]
pub(super) struct Lent {
    /// Whether a batch runs that it is lent to.
    lent: bool,
    /// Whether that batch has a `clipboard` line.
    lends: bool,
    /// How many lines of it came before the part that runs.
    pub before: usize,
    /// Whether the platform has the person's own aside.
    kept: bool,
    /// What keeps the other agents from it meanwhile.
    _alone: Option<File>,
    /// What a line of this batch put there, or a key of it copied, by its
    /// stamp.
    own: Option<u64>,
    /// The stamp from before the last key that copies, until it was read.
    copied: Option<u64>,
    /// When the last paste went out.
    pasted: Option<Duration>,
    /// What the person was asked about, or needed no question, by its stamp.
    judged: Option<u64>,
    /// How long an app may take to copy or to paste: `drive.clipboard_millis`.
    takes: Duration,
    clips: Box<Clips>,
}

fn is_clipboard(command: &Command) -> bool {
    matches!(command, Command::Clipboard { .. })
}

impl Session {
    /// Runs a batch with `run`, and at its end gives back what was on the
    /// clipboard, whatever became of the batch. One that runs in parts is
    /// lent it once, for all of them.
    pub(super) fn lending(
        &mut self,
        platform: &mut dyn Platform,
        batch: &[Command],
        run: impl FnOnce(&mut Self, &mut dyn Platform) -> Result<BatchResult, Error>,
    ) -> Result<BatchResult, Error> {
        if self.lent.lent {
            return run(self, platform);
        }
        let was_paused = self.paused();
        self.lent = Lent {
            lent: true,
            lends: batch.iter().any(is_clipboard),
            takes: self.lent.takes,
            ..Lent::default()
        };
        let ran = run(self, platform);
        let clips = self.returns(platform, was_paused);
        ran.map(|mut ran| {
            if !was_paused && self.paused() && !self.stopped() {
                let why = || self.person.why().to_owned();
                ran.paused.get_or_insert_with(why);
            }
            BatchResult { clips, ..ran }
        })
    }

    /// The lines are over and their watch with them. While the clipboard is
    /// lent another goes on until `returns`, which waits for a paste: what
    /// the person copies meanwhile is theirs. Without one it is as if they
    /// did nothing.
    pub(super) fn watch_lent(&mut self, platform: &mut dyn Platform) {
        if self.lent.kept && !self.paused() {
            _ = self.person.start(platform);
        }
    }

    fn returns(&mut self, platform: &mut dyn Platform, was_paused: bool) -> Box<Clips> {
        let lent = std::mem::take(&mut self.lent);
        self.lent.takes = lent.takes;
        let mut clips = lent.clips;
        if !lent.kept {
            return clips;
        }
        if let Some(pasted) = lent.pasted {
            let left = (pasted + lent.takes).saturating_sub(self.now());
            if !left.is_zero() {
                (self.pause)(left);
            }
        }
        // Only their input tells that what is there now is theirs, also what
        // they did since the last line looked.
        self.person.last_look(platform);
        // Nothing more can be done about a watch that will not end.
        _ = platform.person_input(PersonWatch::End);
        let theirs = self.paused() && !was_paused;
        let given = platform.clipboard().and_then(|clipboard| {
            let leave = theirs && Some(clipboard.held()?.stamp) != lent.own;
            clipboard.give_back(leave)
        });
        clips.lost = given.err().map(|error| error.message);
        clips
    }

    /// Before a line acts: a key that copies in a batch that lends the
    /// clipboard has the person's own taken aside first.
    pub(super) fn before_copy(
        &mut self,
        platform: &mut dyn Platform,
        mode: Mode,
        command: &Command,
    ) -> Result<(), Error> {
        let drives = matches!(mode, Mode::Auto | Mode::Drive);
        if self.lent.lends && drives && presses(command, copies) {
            self.keep(platform)?;
            self.lent.copied = Some(platform.clipboard()?.held()?.stamp);
        }
        Ok(())
    }

    /// After a line that pressed keys: a paste has the end of the batch wait for it. What
    /// a key copied is known for the session's from here on, so that it is not
    /// left there for the person's when they take over next. `whose` looks once
    /// more: a slow app may copy later.
    pub(super) fn after_keys(&mut self, platform: &mut dyn Platform, command: &Command) {
        if !self.lent.kept {
            return;
        }
        if let (Some(before), true) = (self.lent.copied, presses(command, copies))
            && let Ok(copy) = self.copy_made(platform, before)
        {
            self.lent.own = Some(copy);
        }
        if presses(command, pastes) {
            self.lent.pasted = Some(self.now());
        }
    }

    /// Has the person's own taken aside, once for a batch.
    fn keep(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        if self.lent.kept {
            return Ok(());
        }
        let seat = self.stop_key.seat.as_ref();
        self.lent._alone = seat.map(Seat::has_the_clipboard).transpose()?;
        platform.clipboard()?.keep()?;
        self.lent.kept = true;
        Ok(())
    }

    /// What the gate says of a `clipboard get`, once it is known whose what is
    /// there is. None for every other line, which `safety::check` judges.
    pub(super) fn whose(
        &mut self,
        platform: &mut dyn Platform,
        command: &Command,
    ) -> Result<Option<Decision>, Error> {
        if self.mode == Mode::DryRun || !matches!(command, Command::Clipboard { does: Clip::Get }) {
            return Ok(None);
        }
        if let Some(before) = self.lent.copied.take() {
            self.lent.own = Some(self.copy_made(platform, before)?);
        }
        let held = platform.clipboard()?.held()?;
        if held.secret {
            return Err(refused(
                "what is on the clipboard is marked by its app as nothing for other programs to \
                 read, as password managers do, so it was not read and nobody was asked",
            ));
        }
        if !held.text {
            return Err(refused("the clipboard holds no text"));
        }
        self.lent.judged = Some(held.stamp);
        let own = self.lent.own == Some(held.stamp);
        Ok(own.then_some(Decision::Allow))
    }

    /// The stamp of what the key copied, once it is there.
    fn copy_made(&mut self, platform: &mut dyn Platform, before: u64) -> Result<u64, Error> {
        let until = self.now() + self.lent.takes;
        loop {
            let now = platform.clipboard()?.held()?.stamp;
            if now != before {
                return Ok(now);
            }
            if self.now() >= until {
                return Err(refused(
                    "the key that copies put nothing new on the clipboard, so what is there is \
                     the person's and was not read; select what is to be copied first",
                ));
            }
            self.stop_key.wait(platform, REST, &mut *self.pause)?;
        }
    }

    /// Runs line `number`, a `clipboard` line that passed its checks. `mode`
    /// is the mode it runs in.
    pub(super) fn clipboard(
        &mut self,
        platform: &mut dyn Platform,
        (number, does, mode): (usize, &Clip, Mode),
    ) -> Result<(), Error> {
        match (does, mode) {
            (Clip::Get, _) => {
                let most = self.limits.text_piece_chars;
                let judged = self.lent.judged;
                let clipboard = platform.clipboard()?;
                is_still(clipboard, judged)?;
                let text = clipboard.text(most.saturating_add(1))?;
                // It may have been copied in between.
                is_still(clipboard, judged)?;
                self.lent
                    .clips
                    .read
                    .push((self.lent.before + number, shorten(&text, most)));
                Ok(())
            }
            (Clip::Set(_) | Clip::Clear, Mode::DryRun | Mode::Guide | Mode::Background) => {
                Err(super::background::needs_drive(self.desktop, CHANGES))
            }
            (Clip::Set(_) | Clip::Clear, Mode::Auto | Mode::Drive) => {
                self.keep(platform)?;
                let clipboard = platform.clipboard()?;
                clipboard.put(match does {
                    Clip::Set(text) => text,
                    Clip::Get | Clip::Clear => "",
                })?;
                self.lent.own = Some(clipboard.held()?.stamp);
                self.lent.copied = None;
                Ok(())
            }
        }
    }
}

impl Lent {
    pub fn of(drive: &Drive) -> Self {
        Self {
            takes: Duration::from_millis(drive.clipboard_millis.into()),
            ..Self::default()
        }
    }
}

/// `stale_ref` when something else is there than what was `judged`.
fn is_still(clipboard: &mut dyn Clipboard, judged: Option<u64>) -> Result<(), Error> {
    if Some(clipboard.held()?.stamp) == judged {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::StaleRef,
        "something else is on the clipboard now, so it was not read",
    ))
}

/// Why background mode changes nothing there.
pub(super) const CHANGES: &str = "the clipboard is the person's";

/// Whether `command` presses a key that is one of `these`, or holds it down.
fn presses(command: &Command, these: fn(&KeyPress) -> bool) -> bool {
    let held = if let Command::Hold {
        what: Hold::Key(combo),
    } = command
    {
        these(&KeyPress {
            combo: *combo,
            repeat: 1,
        })
    } else {
        false
    };
    held || matches!(command, Command::Key { presses } if presses.iter().any(these))
}

/// Stops a `clipboard set` that asks for more than `limits` allow.
pub(super) fn too_long(does: &Clip, limits: &Limits) -> Option<String> {
    let Clip::Set(text) = does else {
        return None;
    };
    let chars = text.chars().count();
    (chars > limits.set_chars).then(|| {
        format!(
            "`clipboard set` puts {chars} characters there, more than limits.set_chars allows ({})",
            limits.set_chars
        )
    })
}

fn refused(why: &str) -> Error {
    Error::new(ErrorCode::Refused, why)
}
