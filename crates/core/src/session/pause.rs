//! The person's own mouse or keyboard pauses a drive session.
//!
//! Drive mode posts input into the same stream the person's mouse and
//! keyboard feed. When they use either while a batch runs, the session
//! stops posting at once, so that it neither fights them for the pointer
//! nor types into what they do, and it posts nothing more until it is told
//! to go on. A pause is not a stop: the stop key ends a session for good
//! and outranks a pause, and `Session::resume` lifts a pause and nothing
//! else.
//!
//! The platform's watch for their input runs from the first line of a
//! drive batch to its last and at no other time, and while a resume
//! listens. A batch looks at what the watch saw before each line, before
//! each event a line posts, through a `wait`, and once more before the
//! watch ends and forgets: input during the last thing a batch did pauses
//! the session too. In background mode and in a dry run nothing is
//! watched. A platform that cannot tell its own input from the person's
//! pauses for nobody, and no result says that it looked.
//!
//! In auto mode the watch starts with the first line of a batch that takes
//! real input and goes on to the end of the batch, and a pause leaves the
//! lines that cannot reach the person's mouse or keyboard (see `auto`).
//!
//! The grace time excuses a hand that is still moving after something
//! only the person did: the request that started the session's first
//! drive batch, and an answer to a question. A later batch begins when
//! its caller says, which says nothing of the person, so their input
//! counts from its first moment: a caller that cuts its work into short
//! batches posts nothing more beside a person who uses the mouse or the
//! keyboard than one that sends a long one.

use std::time::{Duration, Instant};

use super::cut::Sent;
use super::stop_key::StopKey;
use crate::config::{Drive, Safety};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{PersonInput, PersonWatch, Platform};

/// The longest a `wait` line sleeps between two looks for the person's
/// input: the slice in which `StopKey::wait` looks at the stop key.
const SLICE: Duration = Duration::from_millis(50);

/// What a paused session answers. It names no tool: `offhand act` has none
/// to offer, and `offhand mcp` adds its own.
const PAUSED: &str = "input that offhand did not post was seen: the person at the machine used \
                      their own mouse or keyboard, or another program posted input. The session \
                      is paused and runs no line until the person says it may go on";

/// The same of an auto session.
const REAL_INPUT_PAUSED: &str = "input that offhand did not post was seen: the person at the \
                                 machine used their own mouse or keyboard, or another program \
                                 posted input. Until the person says it may go on, the session \
                                 posts no real input, opens and brings forward no window, moves no \
                                 keyboard focus, and does nothing to its window while that is in \
                                 front; any other line still runs";

/// A watch that should run and does not: a session that cannot see the
/// person take the mouse does not post input beside them.
fn cannot_watch(error: &Error) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "the person's own mouse and keyboard cannot be watched ({}: {}), and drive mode does \
             not post input that their own could not pause",
            error.code.as_str(),
            error.message
        ),
    )
}

/// The watch for the person's input while one drive batch runs. Dropping
/// it ends the watch: however the batch ends, a panic included.
pub(super) struct Watching<'a> {
    platform: &'a mut dyn Platform,
    runs: bool,
}

impl Watching<'_> {
    pub fn platform(&mut self) -> &mut dyn Platform {
        self.platform
    }
}

impl<'a> Watching<'a> {
    /// The watch of an auto batch, which `Pause::begins` starts when a line
    /// takes real input. To end one that never started does nothing.
    pub fn later(platform: &'a mut dyn Platform) -> Self {
        let runs = true;
        Self { platform, runs }
    }
}

impl Drop for Watching<'_> {
    fn drop(&mut self) {
        if self.runs {
            // Nothing more can be done about a watch that will not end.
            let _ = self.platform.person_input(PersonWatch::End);
        }
    }
}

/// Whether one session is paused, and how it comes to be.
pub(super) struct Pause {
    /// Whether a move of the pointer alone counts as the person's input.
    moves: bool,
    /// How long their input does not count after the session's first
    /// batch began and after they answered a question.
    grace: Duration,
    /// Whether a batch of this session has been watched.
    begun: bool,
    /// Since when the watch of a batch after the first looks. Input since
    /// then has no grace, until an answer moves the watch on from it.
    bare: Option<Instant>,
    /// How long a resume listens before it lifts the pause.
    quiet: Duration,
    /// How long presses of the stop key may take to stop the session: a
    /// pause waits that long before it is reported, so that a stop the
    /// person was making is reported as the stop it is.
    stop_within: Duration,
    paused: bool,
    /// What a line that the pause keeps from running is answered.
    says: &'static str,
    /// Whether `window front` may press its one key when the system
    /// refuses it the front (`drive.front_tap`, see `window`). It is kept
    /// here, beside the person's input, because the key is posted input
    /// that their own pauses.
    front_tap: bool,
    /// How fast a pointer move travels (`drive.pointer_speed`, see
    /// `travel`), kept here as `front_tap` is: each step of the way is
    /// posted input that their own pauses.
    pointer_speed: u32,
    /// Whether the line that runs has posted input beside the person's.
    pub posted: bool,
    /// How much of it, for the answer of one that ends part way.
    pub sent: Sent,
}

impl Pause {
    /// A session in `mode` that is not paused, with the default `[drive]`
    /// and `[safety]` settings; `drive_as` and `stop_as` take the
    /// configured ones.
    pub fn new(mode: Mode) -> Self {
        let says = match mode {
            Mode::Auto => REAL_INPUT_PAUSED,
            // Only drive mode's is ever said.
            Mode::DryRun | Mode::Background | Mode::Drive => PAUSED,
        };
        let mut pause = Self {
            moves: false,
            grace: Duration::ZERO,
            begun: false,
            bare: None,
            quiet: Duration::ZERO,
            stop_within: Duration::ZERO,
            paused: false,
            says,
            front_tap: false,
            pointer_speed: 0,
            posted: false,
            sent: Sent::default(),
        };
        pause.drive_as(&Drive::default());
        pause.stop_as(&Safety::default());
        pause
    }

    /// Takes from `drive` what counts as the person's input and when.
    pub fn drive_as(&mut self, drive: &Drive) {
        let millis = |millis: u32| Duration::from_millis(u64::from(millis));
        self.moves = drive.pause_on_move;
        self.grace = millis(drive.pause_grace_millis);
        self.quiet = millis(drive.pause_quiet_millis);
        self.front_tap = drive.front_tap;
        self.pointer_speed = drive.pointer_speed;
    }

    /// Whether `window front` may press its one key (see `front_tap`).
    pub const fn front_tap(&self) -> bool {
        self.front_tap
    }

    /// How fast a pointer move travels, in screen points per second; 0
    /// jumps (see `travel`).
    pub const fn pointer_speed(&self) -> u32 {
        self.pointer_speed
    }

    /// Takes from `safety` how long the stop key's presses may take.
    pub fn stop_as(&mut self, safety: &Safety) {
        self.stop_within = Duration::from_millis(u64::from(safety.stop_millis));
    }

    pub const fn paused(&self) -> bool {
        self.paused
    }

    /// What a batch is answered while the session is paused. `Ok` while it
    /// is not.
    pub fn refuses(&self) -> Result<(), Error> {
        if self.paused {
            Err(Error::new(ErrorCode::Refused, self.says))
        } else {
            Ok(())
        }
    }

    /// Whether `error` is the one of `refuses`, also behind what a line that
    /// it cut had posted (see `cut`).
    pub fn is(&self, error: &Error) -> bool {
        self.before(error).is_some()
    }

    /// What `error`, one of `refuses`, says before its words. None for any
    /// other error.
    fn before<'a>(&self, error: &'a Error) -> Option<&'a str> {
        let paused = self.refuses().err()?;
        let before = error.message.strip_suffix(&paused.message)?;
        (error.code == paused.code).then_some(before)
    }

    /// Starts the watch for one batch when `drives`, and for nothing
    /// otherwise. `refused` when the platform has a watch that does not
    /// start. The first watch of a session has the grace time from its
    /// start, and no later one has.
    pub fn watch<'a>(
        &mut self,
        platform: &'a mut dyn Platform,
        drives: bool,
    ) -> Result<Watching<'a>, Error> {
        let runs = drives && self.start(platform)?;
        Ok(Watching { platform, runs })
    }

    /// Whether the platform now watches: one that cannot tell its own input
    /// from the person's does not.
    fn start(&mut self, platform: &mut dyn Platform) -> Result<bool, Error> {
        let start = PersonWatch::Start { moves: self.moves };
        let seen = (platform.person_input(start)).map_err(|error| cannot_watch(&error))?;
        if let Some(seen) = seen {
            self.bare = self.begun.then_some(seen.since);
            self.begun = true;
        }
        Ok(seen.is_some())
    }

    /// `check`, before an auto line takes real input, with the watch started
    /// if none runs yet.
    pub fn begins(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        self.refuses()?;
        let seen = platform.person_input(PersonWatch::Look);
        if seen.map_err(|error| cannot_watch(&error))?.is_none() {
            self.start(platform)?;
        }
        self.check(platform)
    }

    /// An auto line is over, so a watch that starts from here on has no
    /// grace time: nothing the person did begins it.
    pub const fn went_on(&mut self) {
        self.begun = true;
    }

    /// A look at what the watch has seen: `refused`, and the session
    /// paused, once the person used their mouse or keyboard and no grace
    /// time excuses it. `Ok` while no watch runs.
    pub fn check(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let seen = platform
            .person_input(PersonWatch::Look)
            .map_err(|error| cannot_watch(&error))?;
        let counts = |seen: PersonInput| {
            // A watch that has moved on from where a later batch began
            // looks since an answer, which has the grace time as the
            // first batch has.
            let grace = match self.bare {
                Some(began) if seen.since <= began => Duration::ZERO,
                Some(_) | None => self.grace,
            };
            seen.latest.is_some_and(|at| at >= seen.since + grace)
        };
        self.paused |= seen.is_some_and(counts);
        self.refuses()
    }

    /// The last look of a batch, before its watch ends and forgets what
    /// it saw: the person's input since the look before, during the last
    /// event a line posted or while a line acted without posting, pauses
    /// the session as any does. It fails no line: the lines that ran stay
    /// reported as run, and the pause refuses the next batch. A session
    /// that is paused by now has nothing to learn from it, and does not
    /// look. An auto line that acts behind takes this look before it.
    pub fn last_look(&mut self, platform: &mut dyn Platform) {
        if !self.paused {
            // A watch that broke by now has no more to say, and the batch
            // posts nothing more beside it.
            let _ = self.check(platform);
        }
    }

    /// A `wait` line of a drive batch: `StopKey::wait`, with a look for
    /// the person's input after each slice too.
    pub fn wait(
        &mut self,
        platform: &mut dyn Platform,
        stop_key: &mut StopKey,
        time: Duration,
        sleep: &mut dyn FnMut(Duration),
    ) -> Result<(), Error> {
        let mut left = time;
        while !left.is_zero() {
            let slice = left.min(SLICE);
            stop_key.wait(platform, slice, sleep)?;
            left -= slice;
            self.check(platform)?;
        }
        Ok(())
    }

    /// What a batch reports for a line that failed with `error`. When the
    /// line began this pause, the stop key is looked at for as long as a
    /// stop may take: a person who presses it is seen by the watch at the
    /// first press, before the presses add up to a stop. If they do, the
    /// stop is what the batch reports, behind what the line had posted. The
    /// line has let go of what it held down by now, so nothing stays down
    /// while this waits.
    pub fn or_stop(
        &self,
        platform: &mut dyn Platform,
        stop_key: &mut StopKey,
        sleep: &mut dyn FnMut(Duration),
        error: Error,
    ) -> Error {
        // An auto line can fail for a reason of its own while paused.
        let Some(before) = self.before(&error) else {
            return error;
        };
        match stop_key.wait(platform, self.stop_within + SLICE, sleep) {
            Err(stop) if stop_key.stopped() => {
                Error::new(stop.code, format!("{before}{}", stop.message))
            }
            // A key that can no longer be watched is no stop.
            Ok(()) | Err(_) => error,
        }
    }

    /// Lifts the pause, and nothing else: `refused` when the session is
    /// not paused, when the person has stopped it, and when they used
    /// their mouse or keyboard in the quiet time this listens for first.
    /// It posts nothing.
    pub fn resume(
        &mut self,
        platform: &mut dyn Platform,
        stop_key: &mut StopKey,
        sleep: &mut dyn FnMut(Duration),
    ) -> Result<(), Error> {
        if !self.paused {
            return Err(Error::new(
                ErrorCode::Refused,
                "the session is not paused, so there is no pause to lift",
            ));
        }
        stop_key.check(platform)?;
        if !self.quiet.is_zero() {
            let mut watch = self.watch(platform, true)?;
            stop_key.wait(watch.platform(), self.quiet, sleep)?;
            let seen = watch.platform().person_input(PersonWatch::Look);
            let seen = seen.map_err(|error| cannot_watch(&error))?;
            if seen.is_some_and(|seen| seen.latest.is_some()) {
                return Err(Error::new(
                    ErrorCode::Refused,
                    format!(
                        "the mouse or the keyboard was used in the {} ms this listened, so the \
                         session stays paused; it goes on when the person says so",
                        self.quiet.as_millis()
                    ),
                ));
            }
        }
        self.paused = false;
        Ok(())
    }
}
