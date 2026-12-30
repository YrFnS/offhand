//! A session: one window at a time, one mode, its current snapshot, and
//! batches.

use std::thread;
use std::time::Duration;

use super::ask::Asking;
use super::auto::RealInput;
use super::change::{self, Screen};
use super::clock::Clock;
use super::hold::{self, Holding};
use super::line::Did;
use super::names::{named_elements, numbers};
use super::pause::{Pause, Watching};
use super::result::{BatchResult, Stop};
use super::stop_key::StopKey;
use super::{own_desktop, point};
use crate::actions::Command;
use crate::config::{Actions, Drive, Limits, Safety};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Shown, Snapshot};
use crate::platform::{Platform, WindowHandle};
use crate::safety::RiskRules;

/// One window at a time, driven in one mode. The caller keeps the platform
/// and lends it to each call.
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
/// runs no line. A dry run posts nothing and watches nothing. A stop from
/// outside, for an agent of the shared list (see `shared`), is looked for
/// at each of those looks and stops it in the same way.
///
/// In drive mode the person's own mouse or keyboard pauses the session
/// (see `pause`): the batch ends at the line it reached, with what that
/// line held down let go, and no batch runs until `resume`. A paused
/// session still observes.
///
/// In auto mode each line is one of background or of drive mode (see
/// `auto`), and all of the above holds for it as for a line of that mode.
pub struct Session {
    /// None for a session `unbound` made, until `bind` gives it a window.
    pub(super) window: Option<WindowHandle>,
    /// That one and the others it may go back to (see `several`).
    pub(super) windows: super::several::Windows,
    /// Where its apps run, which says what background mode performs.
    pub(super) desktop: Desktop,
    pub(super) mode: Mode,
    pub(super) rules: RiskRules,
    pub(super) limits: Limits,
    pub(super) actions: Actions,
    /// The number of the current snapshot; 0 before the first one.
    pub(super) number: u64,
    pub(super) snapshot: Option<Snapshot>,
    /// The last reading a line made since, whose handles are then good.
    pub(super) later: Option<Snapshot>,
    /// What the picture sent with the current snapshot showed, which is
    /// what a point is a pixel of (see `point`). No pixel of it is kept.
    pub(super) picture: Option<Shown>,
    /// Whether a `window` line made it forget that picture (see `window`).
    pub(super) reshaped: bool,
    /// Whether the batch that runs is a piece of one (see `arrived`).
    pub(super) more_to_come: bool,
    /// On the agent's own desktop, the element of the current snapshot the
    /// last `focus` line named: where `type` and `key` go (see `own_input`).
    pub(super) typing: Option<u32>,
    /// Whether the last batch looked for a change and saw none, and named
    /// no element that such a look leaves out.
    pub(super) unmoved: bool,
    /// Whether a look at a long window saw it move since the snapshot was
    /// read (see `glance`).
    pub(super) strayed: bool,
    /// The last look after the last batch, where it read the whole window,
    /// and when it had: the first of the reads that show it at rest.
    pub(super) glanced: Option<(Snapshot, Duration)>,
    pub(super) opening: super::brought::Opening,
    pub(super) opens: super::close::Opens,
    pub(super) lent: super::clipboard::Lent,
    pub(super) drawn: super::marks::Drawn,
    /// What guide mode has drawn (see `guide`).
    pub(super) shapes: crate::platform::Drawing,
    /// Whether a line acted since the window was read at rest (see `names`).
    pub(super) stirred: bool,
    pub(super) pieces: super::piece::Pieces,
    pub(super) asking: Asking,
    pub(super) stop_key: StopKey,
    /// Whether another agent kept the last batch off the window (`shared`).
    pub(super) kept_off: bool,
    /// Whether the person's own input has paused the session.
    pub(super) person: Pause,
    /// Whether auto mode may use their mouse and keyboard (see `auto`).
    pub(super) real: RealInput,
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
            windows: super::several::Windows::default(),
            desktop: Desktop::Person,
            mode,
            rules,
            limits,
            actions,
            number: 0,
            snapshot: None,
            later: None,
            picture: None,
            reshaped: false,
            more_to_come: false,
            typing: None,
            unmoved: false,
            strayed: false,
            glanced: None,
            opening: super::brought::Opening::default(),
            opens: super::close::Opens::default(),
            lent: super::clipboard::Lent::of(&Drive::default()),
            drawn: super::marks::Drawn::default(),
            shapes: crate::platform::Drawing::default(),
            stirred: false,
            pieces: super::piece::Pieces::default(),
            asking: Asking::from_settings(&Safety::default()),
            stop_key: StopKey::from_settings(&Safety::default()),
            kept_off: false,
            person: Pause::new(mode),
            real: Drive::default().allow.into(),
            pause: Box::new(thread::sleep),
            clock: Clock::default(),
        }
    }

    /// Takes from `safety` how long a question to the person at the machine
    /// waits and how much of the caller's and the screen's text it shows,
    /// and which key, pressed how often and how fast, stops the session.
    #[must_use]
    pub fn with_confirmation(mut self, safety: &Safety) -> Self {
        let most = self.asking.most;
        self.asking = Asking::from_settings(safety);
        self.asking.most = most;
        self.stop_key.set(safety);
        self.person.stop_as(safety);
        self
    }

    /// Lets the session put at most `most` questions to the person at the
    /// machine. A line that would need one more is stopped as one they said
    /// no to, and nobody is asked. By default it is held to no number.
    #[must_use]
    pub const fn with_questions(mut self, most: usize) -> Self {
        self.asking.most = most;
        self
    }

    /// Takes from `drive` whether an auto session may use the person's real
    /// mouse and keyboard, how their own input pauses that, whether `window
    /// front` may press its key and how fast the pointer travels, in place
    /// of the default `[drive]` settings.
    #[must_use]
    pub fn with_person(mut self, drive: &Drive) -> Self {
        self.person.drive_as(drive);
        self.real = drive.allow.into();
        self.lent = super::clipboard::Lent::of(drive);
        self
    }

    /// Replaces the sleep behind `wait`, so a test takes no real time.
    #[must_use]
    pub fn with_pause(mut self, pause: impl FnMut(Duration) + 'static) -> Self {
        self.pause = Box::new(pause);
        self
    }

    /// Reads the window's tree, and those of the windows it owns, into a new
    /// current snapshot and gives it with its number (see `side`). Refs to an
    /// older one are stale from here on, and a failure leaves none.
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
        (self.later, self.reshaped, self.stirred) = (None, false, false);
        (self.strayed, self.glanced) = (false, None);
        let read = Snapshot::read(platform, self.window.ok_or_else(own_desktop::no_window)?)?;
        self.number = self.stop_key.side.next(self.number);
        self.opening.unseen = false;
        self.windows.unread = false;
        self.knows_own(platform);
        let snapshot: &Snapshot = self.snapshot.insert(read);
        Ok((self.number, snapshot))
    }

    /// Runs `batch` in order against snapshot number `snapshot`, 0 before the
    /// first `observe` and with no window. The first line that fails or is
    /// refused stops the batch and drops the rest. So does the person at the
    /// machine, with the stop key: the line about to run is `refused`, and
    /// so is a drive line it cuts short, which does not count as done and
    /// whose answer says how much of it had been posted (see `cut`).
    ///
    /// Fails as a whole with `stale_ref`, before any line runs, when
    /// `snapshot` is not the current number, when a line gives an element by
    /// number and no snapshot is current, or when one names a point and the
    /// current snapshot came with no picture (see `pictured`); and with
    /// `refused` once the person has stopped the session, and while another
    /// agent works the window a line acts on (see `shared`). A line that
    /// calls its element by name needs no snapshot (see `names`).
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
        self.glanced = None;
        // A stopped session says so, whatever else is wrong with the batch.
        if self.stopped() {
            self.may_act(platform)?;
        }
        // So does a paused one, after the stop key, which outranks it. An
        // auto session goes on with what needs no real input.
        if self.paused() && self.real_input().is_none() {
            self.may_act(platform)?;
            self.person.refuses()?;
        }
        let batch = &*hold::plan(batch)?;
        let first = snapshot == 0 && self.window.is_none();
        if snapshot != self.number && !first {
            return Err(self.not_current(snapshot));
        }
        let has_a_number = |command: &Command| !numbers(command).is_empty();
        if self.snapshot.is_none() && batch.iter().any(has_a_number) {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "the batch names an element and no snapshot is current; observe first",
            ));
        }
        point::need_a_picture(self.picture.as_ref(), self.reshaped, batch)?;
        let ran = self.lending(platform, batch, |session, platform| {
            let begun = session.begins(platform, batch);
            begun.and_then(|()| session.lines(platform, batch))
        });
        self.rests();
        ran
    }

    /// `run`, for a batch that passed what is asked of it as a whole.
    fn lines(
        &mut self,
        platform: &mut dyn Platform,
        batch: &[Command],
    ) -> Result<BatchResult, Error> {
        let (mut stopped, typing, paused) = (None, self.typing, self.paused());
        // Whether a line that ran may have changed the window, and whether
        // one found its element already as it asks and so did nothing.
        let (mut acted, mut already, mut did) = (false, false, Did::default());
        // The person's own input is watched from here to the last line, and
        // in auto mode as `mode_of` says, line by line.
        let auto = self.real_input().is_some();
        let mut watching = match self.mode {
            Mode::DryRun | Mode::Guide | Mode::Background => self.person.watch(platform, false)?,
            Mode::Auto => Watching::later(platform),
            Mode::Drive => self.person.watch(platform, true)?,
        };
        let mut watch = Holding::new(watching.platform(), self.person.down.clone());
        for (index, command) in batch.iter().enumerate() {
            let platform = watch.platform();
            let mut ran = self.may_act(platform).and_then(|()| self.in_time());
            if !auto {
                ran = ran.and_then(|()| self.person.check(platform));
            }
            let ran = ran.and_then(|()| self.line(platform, (index + 1, command), &mut did));
            if auto {
                self.person.went_on();
            }
            match ran {
                Ok(true) => already = true,
                Ok(false) => acted |= change::acts(command),
                Err(error) => {
                    watch.let_go();
                    let platform = watch.platform();
                    let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
                    let error = if paused {
                        error
                    } else {
                        self.person.or_stop(platform, stop_key, sleep, error)
                    };
                    let line = index + 1;
                    stopped = Some(Stop { line, error });
                    break;
                }
            }
        }
        drop(watch);
        self.person.last_look(watching.platform());
        drop(watching);
        self.watch_lent(platform);
        let done = stopped.as_ref().map_or(batch.len(), |stop| stop.line - 1);
        let screen = self.screen_after(platform, acted, already && !did.began);
        // A line that was not looked up names what it names in `batch`.
        let unfound = batch[did.looked_up..].iter().flat_map(named_elements);
        let named = did.named.iter().copied().chain(unfound);
        self.unmoved =
            matches!(screen, Screen::Unchanged { .. }) && self.printed_all(named, typing);
        let mut notes = platform.notes();
        self.marks_end(platform, &mut notes);
        Ok(BatchResult {
            done,
            dropped: batch.len() - done - usize::from(stopped.is_some()),
            stopped,
            began: did.began,
            screen,
            ways: did.ways,
            // A stop outranks it.
            paused: (!paused && self.paused() && !self.stopped())
                .then(|| self.person.why().to_owned()),
            notes: notes.into(),
            clips: Box::default(),
        })
    }

    /// The mode the session was made in. Nothing changes it.
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether the person has stopped this session, with the stop key or
    /// from outside. Nothing lifts that stop.
    pub fn stopped(&self) -> bool {
        self.stop_key.stopped()
    }

    /// Whether the person's own mouse or keyboard has paused this session,
    /// which only a drive or an auto session can be: of an auto one, its
    /// real input. `resume` lifts it.
    pub const fn paused(&self) -> bool {
        self.person.paused()
    }
}
