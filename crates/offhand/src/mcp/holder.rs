//! The one session an MCP server holds for its whole life: one mode, the
//! window the first `observe` that worked bound it to, and whether it is
//! stopped: by the caller, or for good by the person at the machine, whose
//! stop key core's session watches from the `observe` that binds it. In
//! drive mode the person's own mouse or keyboard pauses it, and in auto
//! mode its real input, which core's session holds and `unpause` lifts.

use offhand_core::actions::parse_batch;
use offhand_core::agents::Seat;
use offhand_core::config::{Actions, Config, Drive, Limits, Safety, ScreenshotSettings};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Filter, Picture};
use offhand_core::platform::{CaptureTarget, Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, HALTED, OVERTAKEN, Session, Side};
use serde_json::Value;

use super::{read_only, unpause};
use crate::args::Pick;
use crate::observe::{print, whole};
use crate::window_form;

mod after;
#[cfg(test)]
mod after_tests;
mod beside;
mod own;
#[cfg(test)]
mod own_named_tests;
#[cfg(test)]
mod own_shown_tests;
#[cfg(test)]
mod own_tests;
mod place;
#[cfg(test)]
mod place_tests;
mod real_input;
#[cfg(test)]
mod real_input_tests;
mod stopped;

pub use beside::{Other, other};

/// The window a session is bound to and the core session that acts on it.
struct Bound {
    /// As the latest `observe` listed it.
    window: Window,
    session: Session,
    /// The number of the latest snapshot.
    number: u64,
    /// Whether that snapshot says too little, so that a picture is due.
    sparse: bool,
    /// Whether `act` chose the window and no line ran on it yet (`after`),
    /// or another agent works it: the next `observe` may name another.
    on_trial: bool,
    /// Whether the session was made for this window (see `unbind`).
    new: bool,
}

pub struct Holder {
    mode: Mode,
    rules: RiskRules,
    limits: Limits,
    actions: Actions,
    /// How the person at the machine is asked about a risky line.
    safety: Safety,
    screenshot: ScreenshotSettings,
    /// How the person's own mouse and keyboard pause a drive session.
    drive: Drive,
    bound: Option<Bound>,
    /// The stop of the caller and of the person's key (see `stopped`), and
    /// the count of lines: this session's alone, or shared with the one on
    /// the other desktop (see `beside`).
    side: Side,
    /// It as one agent of the list on this computer. None for one that
    /// cannot act.
    seat: Option<Seat>,
    /// Whether the reply now being written is owed a picture.
    owed: bool,
    /// Whether the server offers only the tools that change nothing.
    read_only: bool,
    /// The desktop the session works on, and what that asks of it (`own`).
    own: own::Own,
    /// What is known of the other desktop. None on a server that works on
    /// one (see `beside`).
    other: Option<Other>,
}

impl Holder {
    /// `mode` is fixed here: the person who starts the server chooses it,
    /// and no tool changes it.
    pub fn new(mode: Mode, config: &Config) -> Result<Self, Error> {
        Ok(Self {
            mode,
            rules: config.risk_rules()?,
            limits: config.limits.clone(),
            actions: config.actions.clone(),
            safety: config.safety.clone(),
            screenshot: config.screenshot.clone(),
            drive: config.drive.clone(),
            bound: None,
            side: Side::default(),
            seat: None,
            owed: false,
            read_only: false,
            own: own::Own::new(config),
            other: None,
        })
    }

    /// The holder of a read-only server. Its session is a dry run whatever
    /// mode was asked for, so that it cannot act: see `read_only`.
    #[must_use]
    pub const fn read_only(mut self) -> Self {
        (self.mode, self.read_only) = (Mode::DryRun, true);
        self
    }

    pub const fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Reads the window `pick` names into a new snapshot and returns its
    /// number, its text form and its JSON form. The window of the first
    /// `observe` that works is the session's window from then on, or the one
    /// that lines of `act` opened and looked in since: naming another is
    /// `refused`, and naming none reads that window again. Once that window
    /// is gone every `observe` is `stale_ref`, also when a new window has
    /// its handle. With `from` it is a piece of one element's text, and the
    /// snapshot stays the current one.
    pub fn observe(
        &mut self,
        platform: &mut dyn Platform,
        pick: &Pick,
        filter: &Filter,
    ) -> Result<(u64, String, Value), Error> {
        self.running()?;
        let text_of = whole::asked(filter)?;
        self.end_trial(platform, pick);
        let bound_to = self.bound.as_ref().map(|bound| bound.window.handle);
        self.still_there(platform)?;
        let again;
        let pick = match (pick, bound_to) {
            (Pick::Keyboard, Some(handle)) => {
                again = Pick::Handle(handle);
                &again
            }
            (Pick::Keyboard, None) | (Pick::Handle(_) | Pick::App(_) | Pick::Title(_), _) => pick,
        };
        let windows = platform.windows()?;
        let window = self.choose(pick, platform, windows)?;
        if let Some(bound) = &self.bound
            && bound.window.handle != window.handle
        {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "this session is bound to the window {}; another window needs another offhand mcp server",
                    window_form::text(&bound.window, self.limits.snapshot_text_chars)
                ),
            ));
        }
        match text_of {
            Some(place) => self.piece(platform, &window, place),
            None => self.read(platform, &window, filter),
        }
    }

    /// A piece of the text of the element `id` of the current snapshot, from
    /// its character `from` on.
    fn piece(
        &mut self,
        platform: &mut dyn Platform,
        window: &Window,
        (id, from): (u32, usize),
    ) -> Result<(u64, String, Value), Error> {
        let Some(bound) = &mut self.bound else {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "the window was not read yet, so the number names nothing; observe it first",
            ));
        };
        let piece = bound.session.text(platform, id, from)?;
        let (text, data) = whole::print(window, &piece, &self.limits);
        Ok((bound.number, text, data))
    }

    /// The part of `observe` that follows the choice of `window`. A first
    /// read that fails binds nothing, so the next `observe` chooses anew.
    /// Apart from `observe` so that a test can fail the read alone.
    pub(super) fn read(
        &mut self,
        platform: &mut dyn Platform,
        window: &Window,
        filter: &Filter,
    ) -> Result<(u64, String, Value), Error> {
        let first = self.bound.is_none();
        // `status` reads no screen, so the window it names says nothing of
        // the keyboard.
        let listed = Window {
            focused: false,
            ..window.clone()
        };
        if first {
            self.bound = Some(self.bind(&listed)?);
        }
        let Some(bound) = &mut self.bound else {
            return Err(own::no_window());
        };
        bound.window = listed;
        let read = match bound.session.observe(platform) {
            Ok((number, snapshot)) => {
                bound.number = number;
                bound.sparse = snapshot.says_too_little(self.screenshot.few_elements);
                print(window, snapshot, filter, &self.limits)
                    .map(|(text, data)| (number, text, data))
            }
            Err(error) => Err(error),
        };
        if first && read.is_err() {
            self.unbind();
        }
        read
    }

    /// Notes whether the reply to the `observe` that just worked is owed a
    /// picture: the caller `asked` for one, or the snapshot says too little.
    pub fn owe_picture(&mut self, asked: bool) {
        self.owed = asked || self.bound.as_ref().is_some_and(|bound| bound.sparse);
    }

    /// Whether the reply now being written is owed a picture. It is asked
    /// once for a reply: the answer after that is no.
    pub const fn owes_picture(&mut self) -> bool {
        std::mem::replace(&mut self.owed, false)
    }

    /// A picture of the session's window whose base64 text holds at most
    /// `room` bytes. It is of the window the session is bound to and of
    /// nothing else on screen, and it is made in memory. No pixel of it is
    /// kept: the session is told its size and the rectangle of the screen
    /// it shows, which is what a point in `act` is a pixel of until the
    /// next `observe`. A picture that fails tells it nothing.
    pub fn picture(&mut self, platform: &mut dyn Platform, room: usize) -> Result<Picture, Error> {
        self.running()?;
        let Some(bound) = &mut self.bound else {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "no window is bound; observe first",
            ));
        };
        let captured = platform.capture(CaptureTarget::Window(bound.window.handle))?;
        let picture = Picture::fitting(&captured, self.screenshot.side_pixels, room)?;
        bound.session.pictured(picture.shot.shown());
        Ok(picture)
    }

    /// Runs `commands`, one per line, against snapshot number `snapshot`.
    pub fn act(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        commands: &str,
    ) -> Result<BatchResult, Error> {
        self.running()?;
        let batch = parse_batch(commands, self.limits.batch_lines)?;
        if batch.is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidCommand,
                "no commands were given",
            ));
        }
        // Before any line runs: nothing is done there unseen.
        self.show_to_person(platform, &batch);
        let mut result = match &mut self.bound {
            // With no window yet there are only the lines that open an app.
            None => self.act_unbound(platform, snapshot, &batch),
            Some(bound) => bound.run(platform, snapshot, &batch, self.own.desktop),
        };
        if let Ok(ran) = &result {
            let ran = &batch[..ran.done.min(batch.len())];
            self.own.notes(ran, platform);
        }
        if let Some(bound) = &self.bound
            && !bound.session.stopped()
        {
            unpause::advise(&mut result, &bound.session);
        }
        result
    }

    /// Whether the person's own mouse or keyboard has paused the session.
    fn paused(&self) -> bool {
        (self.bound.as_ref()).is_some_and(|bound| bound.session.paused())
    }

    /// Whether the session has taken up every line `limits.session_lines`
    /// allows, so that every `act` is refused. Nothing lifts that.
    fn used_up(&self) -> bool {
        self.side.used_up(self.limits.session_lines)
    }

    /// Lifts that pause, and nothing else: `refused` while the session is
    /// stopped, when it is not paused, and when the person is still at the
    /// mouse or the keyboard.
    pub fn unpause(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        self.running()?;
        let Some(bound) = &mut self.bound else {
            return Err(Error::new(
                ErrorCode::Refused,
                "the session is not paused, so there is no pause to lift",
            ));
        };
        bound.session.resume(platform)
    }

    /// Four lines: the mode and the desktop, the bound window, the current
    /// snapshot number, and whether the session is stopped or paused, and
    /// before the last its number in the list of agents, once it acts. A
    /// session that is not on the desktop asked for says so in a line
    /// after the first (see `Desktop::set_aside`), and one in auto mode
    /// whether it may use real input. It reads no screen and
    /// looks at no key: of the person's stop it knows what the last
    /// `observe`, `act` or `status_after_look` saw.
    pub fn status(&self) -> String {
        self.report(None)
    }

    /// `status`, after the bound session has looked at its stop key, so a
    /// stop the person made while no call was in progress is reported. It
    /// reads no screen either. When the key cannot be watched, the last
    /// line says so after what it says anyway.
    pub fn status_after_look(&mut self, platform: &mut dyn Platform) -> String {
        self.look_for_watch(platform);
        let mut unwatched = None;
        if let Some(bound) = &mut self.bound {
            unwatched = bound.session.may_act(platform).err();
        }
        // The caller's own stop is said as what it is, and is no key that
        // cannot be watched.
        let key = |why: &&Error| ![HALTED, OVERTAKEN].contains(&&*why.message);
        self.report(unwatched.as_ref().filter(key))
    }

    fn report(&self, unwatched: Option<&Error>) -> String {
        let (window, snapshot) = self.bound.as_ref().map_or_else(
            || ("none".to_owned(), "none".to_owned()),
            |bound| {
                (
                    window_form::text(&bound.window, self.limits.snapshot_text_chars),
                    bound.number.to_string(),
                )
            },
        );
        format!(
            "mode {}{}{}\n{}{}window {window}\nsnapshot {snapshot}\n{}{}",
            self.mode.as_str(),
            self.own.said(self.bound.is_some()),
            read_only::note(self.read_only),
            self.own.aside(),
            self.real_input(),
            self.place(),
            self.state(unwatched)
        )
    }
}
