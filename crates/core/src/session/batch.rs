//! A session: one window, one mode, its current snapshot, and batches.

use std::thread;
use std::time::Duration;

use super::admit::{Step, admit, named_elements};
use super::ask::Asking;
use super::change::{self, Screen};
use super::clock::Clock;
use super::pause::Pause;
use super::result::{BatchResult, Stop};
use super::stop_key::StopKey;
use super::{background, drive, limits, own_desktop, own_input, point};
use crate::actions::Command;
use crate::config::{Actions, Drive, Limits, Safety};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Shown, Snapshot};
use crate::platform::{Platform, WindowHandle};
use crate::safety::RiskRules;

/// One window driven in one mode. The caller keeps the platform and lends
/// it to each call.
///
/// In background and drive mode, a line the safety gate stops is put to
/// the person at the machine through `Platform::confirm`, and runs only on
/// their yes: that line, that once. A dry run asks nobody.
///
/// In those two modes the person can also stop the session for good, by
/// pressing the stop key as `[safety]` says. The key is watched from the
/// first `observe` or `run`, and looked at before every line, again when
/// the line has passed its checks and is about to act, through every
/// `wait`, and between the looks at the window that follow a batch,
/// however short their pause. In drive mode it is also looked at before
/// each event a line posts, so a stop cuts a line short: what the line
/// holds down is let go, and what it has posted stays posted. A press of
/// the stop key that a drive line posts itself is offhand's and stops
/// nothing, and each event of that key is followed by a sleep of
/// `safety.stop_pace_millis`. A session whose stop key cannot be watched
/// runs no line. A dry run posts nothing and watches nothing.
///
/// In drive mode the person's own mouse or keyboard pauses the session
/// (see `pause`): the batch ends at the line it reached, with what that
/// line held down let go, and no batch runs until `resume`. A paused
/// session still observes.
pub struct Session {
    /// None for a session `unbound` made, until `bind` gives it a window.
    pub(super) window: Option<WindowHandle>,
    /// Where its apps run, which says what background mode performs.
    pub(super) desktop: Desktop,
    pub(super) mode: Mode,
    rules: RiskRules,
    pub(super) limits: Limits,
    actions: Actions,
    /// The number of the current snapshot; 0 before the first one.
    pub(super) number: u64,
    pub(super) snapshot: Option<Snapshot>,
    /// What the picture sent with the current snapshot showed, which is
    /// what a point is a pixel of (see `point`). No pixel of it is kept.
    pub(super) picture: Option<Shown>,
    /// Whether a `window` line made it forget that picture (see `window`).
    pub(super) reshaped: bool,
    /// On the agent's own desktop, the element of the current snapshot the
    /// last `focus` line named: where `type` and `key` go (see `own_input`).
    pub(super) typing: Option<u32>,
    /// How many lines the session has taken up, whatever became of them.
    lines: usize,
    asking: Asking,
    pub(super) stop_key: StopKey,
    /// Whether the person's own input has paused the session.
    person: Pause,
    pub(super) pause: Box<dyn FnMut(Duration)>,
    /// What steps are timed by (see `clock`).
    pub(super) clock: Clock,
}

impl Session {
    /// `limits` bounds what one line and the whole session may ask for, and
    /// `actions` fills in what a line leaves open. The person at the machine
    /// is asked, and stops the session, as the default `[safety]` settings
    /// say; `with_confirmation` takes the configured ones.
    pub fn new(
        window: WindowHandle,
        mode: Mode,
        rules: RiskRules,
        limits: Limits,
        actions: Actions,
    ) -> Self {
        let mut session = Self::unbound(mode, rules, limits, actions);
        session.window = Some(window);
        session
    }

    /// `new`, with no window yet: a session that opens its app first, as
    /// one on the agent's own desktop must (see `own_desktop`). Until
    /// `bind` it runs the lines that need no window, `open`, `wait` and
    /// `confirm`, and fails every other, and `observe`, with `stale_ref`.
    pub fn unbound(mode: Mode, rules: RiskRules, limits: Limits, actions: Actions) -> Self {
        Self {
            window: None,
            desktop: Desktop::Person,
            mode,
            rules,
            limits,
            actions,
            number: 0,
            snapshot: None,
            picture: None,
            reshaped: false,
            typing: None,
            lines: 0,
            asking: Asking::from_settings(&Safety::default()),
            stop_key: StopKey::from_settings(&Safety::default()),
            person: Pause::new(),
            pause: Box::new(thread::sleep),
            clock: Clock::default(),
        }
    }

    /// Takes from `safety` how long a question to the person at the machine
    /// waits and how much of the caller's and the screen's text it shows,
    /// and which key, pressed how often and how fast, stops the session.
    #[must_use]
    pub fn with_confirmation(mut self, safety: &Safety) -> Self {
        self.asking = Asking::from_settings(safety);
        self.stop_key = StopKey::from_settings(safety);
        self.person.stop_as(safety);
        self
    }

    /// Takes from `drive` how the person's own input pauses a drive
    /// session, whether `window front` may press its key and how fast the
    /// pointer travels, in place of the default `[drive]` settings.
    #[must_use]
    pub fn with_person(mut self, drive: &Drive) -> Self {
        self.person.drive_as(drive);
        self
    }

    /// Replaces the sleep behind `wait`, so a test takes no real time.
    #[must_use]
    pub fn with_pause(mut self, pause: impl FnMut(Duration) + 'static) -> Self {
        self.pause = Box::new(pause);
        self
    }

    /// Reads the window's tree, and those of the windows it owns, into a
    /// new current snapshot and returns it with its number; the first is 1.
    /// Refs to an older one are stale from here on, and a failure leaves none.
    ///
    /// `refused`, with nothing read, once the person at the machine has
    /// stopped the session.
    pub fn observe(&mut self, platform: &mut dyn Platform) -> Result<(u64, &Snapshot), Error> {
        // A session whose stop key cannot be watched may still read: a
        // read acts on nothing.
        if let Err(stop) = self.may_act(platform)
            && self.stop_key.stopped()
        {
            return Err(stop);
        }
        // The platform ends the old handles' life with this call.
        (self.snapshot, self.picture, self.typing) = (None, None, None);
        self.reshaped = false;
        let read = Snapshot::read(platform, self.window.ok_or_else(own_desktop::no_window)?)?;
        self.number += 1;
        let snapshot: &Snapshot = self.snapshot.insert(read);
        Ok((self.number, snapshot))
    }

    /// Runs `batch` in order against snapshot number `snapshot`; pass 0
    /// before the first `observe` and with no window. The first line that fails or is refused
    /// stops the batch and drops the rest. So does the person at the
    /// machine, with the stop key: the line about to run is `refused`, and
    /// so is a drive line it cuts short, which does not count as done.
    ///
    /// Fails as a whole with `stale_ref`, before any line runs, when
    /// `snapshot` is not the current number, when a line names an element
    /// and no snapshot is current, or when one names a point and the
    /// current snapshot came with no picture (see `pictured`); and with
    /// `refused` once the person has stopped the session.
    ///
    /// In background and drive mode, when a line that acts has run, it
    /// then looks at the window again for a change, as `limits` bounds it
    /// (see `change`), and the result says what it saw. That look replaces
    /// no snapshot: every ref stays as valid or as stale as it was. A line
    /// that found its element already as it asks did nothing, and is no
    /// reason to look: the result says `Screen::Already` when no other
    /// line that ran acts, and the batch did not stop at one that had
    /// passed its checks and may have acted before it failed.
    pub fn run(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        batch: &[Command],
    ) -> Result<BatchResult, Error> {
        self.clock.forget();
        // A stopped session says so, whatever else is wrong with the batch.
        if self.stopped() {
            self.may_act(platform)?;
        }
        // So does a paused one, after the stop key, which outranks it.
        if self.paused() {
            self.may_act(platform)?;
            self.person.refuses()?;
        }
        let first = snapshot == 0 && self.window.is_none();
        if snapshot != self.number && !first {
            return Err(Error::new(
                ErrorCode::StaleRef,
                format!(
                    "snapshot {snapshot} is not the current one ({}); observe again",
                    self.number
                ),
            ));
        }
        let names_an_element = |command: &Command| !named_elements(command).is_empty();
        if self.snapshot.is_none() && batch.iter().any(names_an_element) {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "the batch names an element and no snapshot is current; observe first",
            ));
        }
        point::need_a_picture(self.picture.as_ref(), self.reshaped, batch)?;
        let drives = match self.mode {
            Mode::DryRun | Mode::Background => false,
            Mode::Drive => true,
        };
        let mut stopped = None;
        // Whether a line that ran may have changed the window, whether one
        // found its element already as it asks and so did nothing, and
        // whether one got as far as acting (see `BatchResult::began`).
        let (mut acted, mut already, mut began) = (false, false, false);
        // The person's own input is watched from here to the last line.
        let mut watch = self.person.watch(platform, drives)?;
        for (index, command) in batch.iter().enumerate() {
            let platform = watch.platform();
            let ran = self
                .may_act(platform)
                .and_then(|()| self.person.check(platform))
                .and_then(|()| self.line(platform, command, &mut began));
            match ran {
                Ok(true) => already = true,
                Ok(false) => acted |= change::acts(command),
                Err(error) => {
                    let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
                    stopped = Some(Stop {
                        line: index + 1,
                        error: self.person.or_stop(platform, stop_key, sleep, error),
                    });
                    break;
                }
            }
        }
        self.person.last_look(watch.platform());
        drop(watch);
        let done = stopped.as_ref().map_or(batch.len(), |stop| stop.line - 1);
        Ok(BatchResult {
            done,
            dropped: batch.len() - done - usize::from(stopped.is_some()),
            stopped,
            began,
            screen: self.screen_after(platform, acted, already && !began),
        })
    }

    /// What the window shows once the lines have run: `acted` when one of
    /// them may have changed it, and `already` when one found its element
    /// already as it asks and none got as far as acting. That one gives the
    /// window no reason to change, so the batch does not look for a change
    /// on its account.
    fn screen_after(&mut self, platform: &mut dyn Platform, acted: bool, already: bool) -> Screen {
        match (self.mode, &self.snapshot) {
            (Mode::DryRun, Some(_) | None) => Screen::NotLooked,
            (Mode::Background | Mode::Drive, Some(snapshot))
                if acted && !self.stop_key.stopped() =>
            {
                let (limits, stop_key, pause) = (&self.limits, &mut self.stop_key, &mut self.pause);
                let look =
                    || change::after_batch(platform, snapshot, limits, stop_key, &mut **pause);
                self.clock.response(look)
            }
            (Mode::Background | Mode::Drive, Some(_) | None) if already && !acted => {
                Screen::Already
            }
            (Mode::Background | Mode::Drive, Some(_) | None) => Screen::NotLooked,
        }
    }

    /// The mode the session was made in. Nothing changes it.
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether the person at the machine has stopped this session with the
    /// stop key. Nothing lifts that stop.
    pub const fn stopped(&self) -> bool {
        self.stop_key.stopped()
    }

    /// Whether the person's own mouse or keyboard has paused this session,
    /// which only a drive session can be. `resume` lifts it.
    pub const fn paused(&self) -> bool {
        self.person.paused()
    }

    /// Whether the session has taken up every line `limits.session_lines`
    /// allows: from then on each line is `refused`, and it still observes.
    pub const fn used_up(&self) -> bool {
        self.lines >= self.limits.session_lines
    }

    /// Lifts a pause, and nothing else: `refused` when the session is not
    /// paused, when the person has stopped it, which nothing lifts, and
    /// when they used their mouse or keyboard while this listened, for
    /// `drive.pause_quiet_millis`. It posts nothing and reads no screen.
    pub fn resume(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
        self.person.resume(platform, stop_key, sleep)
    }

    /// A look at the stop key, in the modes that act: `refused` once the
    /// person has stopped the session, and while the key cannot be watched.
    /// It reads no screen. `run` looks by itself; this is for a caller that
    /// wants to know between two calls. Nothing is held down between two
    /// lines (see `held`), so a stop seen here leaves nothing held.
    pub fn may_act(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        match self.mode {
            Mode::DryRun => Ok(()),
            Mode::Background | Mode::Drive => self.stop_key.check(platform),
        }
    }

    /// The one path from a command to the platform: the limits, the
    /// checks, then the mode. True when the checks found nothing left to
    /// do: the element already is as the line asks. `began` is set when a
    /// line that acts passed its checks, whatever became of it then.
    fn line(
        &mut self,
        platform: &mut dyn Platform,
        command: &Command,
        began: &mut bool,
    ) -> Result<bool, Error> {
        if self.used_up() {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "the session has taken up the {} lines limits.session_lines allows; start a new session",
                    self.limits.session_lines
                ),
            ));
        }
        self.lines += 1;
        limits::check(command, &self.limits)?;
        let frame = self.frame();
        let step = admit(
            platform,
            frame,
            self.snapshot.as_ref(),
            command,
            &self.rules,
            self.actions.scroll_amount,
            match self.mode {
                Mode::DryRun => None,
                Mode::Background | Mode::Drive => Some(self.asking),
            },
        )?;
        let already = matches!(step, Step::Already);
        let drives = match self.mode {
            Mode::DryRun => return Ok(already),
            Mode::Background => false,
            Mode::Drive => true,
        };
        // A second look, between the checks and the act: `admit` can last
        // as long as a question to the person stays open, and they may have
        // stopped the session meanwhile, whatever the question was told.
        self.stop_key.check(platform)?;
        *began |= change::acts(command) && !already;
        self.reshaping(&step);
        let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
        let (limits, person, window) = (&self.limits, &mut self.person, self.window);
        let (snapshot, rules) = (self.snapshot.as_ref(), &self.rules);
        let mut go = super::rejudge::again(frame, snapshot, rules, self.asking);
        let performed = if drives {
            let given = (limits, stop_key, person);
            drive::perform(platform, window, &step, given, sleep, &mut go)
        } else {
            let (on, again) = ((self.window, self.desktop), &mut go);
            let posting = super::own_post::Posting {
                rules,
                again,
                snapshot,
            };
            background::perform(platform, &step, limits, on, stop_key, sleep, posting)
        };
        performed?;
        self.typing = own_input::target_after(self.desktop, command, self.typing);
        Ok(already)
    }
}
