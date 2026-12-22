//! The one session an MCP server holds for its whole life: one mode, the
//! window the first `observe` that worked bound it to, and whether it is
//! stopped: by the caller, or for good by the person at the machine, whose
//! stop key core's session watches from the `observe` that binds it. In
//! drive mode the person's own mouse or keyboard pauses it, which core's
//! session holds and `unpause` lifts.

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Config, Drive, Limits, Safety, ScreenshotSettings};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Filter, Picture};
use offhand_core::platform::{CaptureTarget, Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_core::text::printable;
use serde_json::Value;

use super::{read_only, unpause};
use crate::args::Pick;
use crate::observe::print;
use crate::window_form;

mod after;
#[cfg(test)]
mod after_tests;
mod own;
#[cfg(test)]
mod own_named_tests;
#[cfg(test)]
mod own_shown_tests;
#[cfg(test)]
mod own_tests;

/// Why a session is stopped. `resume` lifts only the kinds its match says
/// it may, so a new kind stops the build there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stopped {
    /// The caller asked, with the tool `stop`.
    Caller,
    /// The person at the machine pressed the stop key. Core's session
    /// holds that stop too, and nothing lifts it there either.
    Person,
}

/// The window a session is bound to and the core session that acts on it.
struct Bound {
    /// As the latest `observe` listed it.
    window: Window,
    session: Session,
    /// The number of the latest snapshot.
    number: u64,
    /// Whether that snapshot says too little, so that a picture is due.
    sparse: bool,
    /// Whether `act` chose the window and no line ran on it yet (`after`).
    on_trial: bool,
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
    stopped: Option<Stopped>,
    /// Whether the reply now being written is owed a picture.
    owed: bool,
    /// Whether the server offers only the tools that change nothing.
    read_only: bool,
    /// The desktop the session works on, and what that asks of it (`own`).
    own: own::Own,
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
            stopped: None,
            owed: false,
            read_only: false,
            own: own::Own::new(config),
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
    /// `observe` that works is the session's window from then on: naming
    /// another is `refused`, and naming none reads that window again. Once
    /// that window is gone every `observe` is `stale_ref`, also when a new
    /// window has its handle.
    pub fn observe(
        &mut self,
        platform: &mut dyn Platform,
        pick: &Pick,
        filter: &Filter,
    ) -> Result<(u64, String, Value), Error> {
        self.running()?;
        self.end_trial(platform, pick);
        let bound_to = self.bound.as_ref().map(|bound| bound.window.handle);
        // The list below is a new truth for every handle in it, so a new
        // window that got the bound one's handle would pass for it there.
        // The platform is asked about the bound window before that, while
        // it still knows which window the handle named; what it answers
        // matters only when the window is gone.
        if let Some(handle) = bound_to
            && let Err(gone) = platform.focused(handle)
            && gone.code == ErrorCode::StaleRef
        {
            return Err(gone);
        }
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
        self.read(platform, &window, filter)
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
        if bound.session.stopped() {
            self.stopped = Some(Stopped::Person);
        }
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
        // With no window yet there are only the lines that open an app.
        let Some(bound) = &mut self.bound else {
            return self.act_unbound(platform, snapshot, &batch);
        };
        let mut result = bound.session.run(platform, snapshot, &batch);
        bound.on_trial &= !(result.as_ref()).is_ok_and(|ran| after::used_window(&batch, ran));
        if bound.session.stopped() {
            self.stopped = Some(Stopped::Person);
        } else if bound.session.paused() {
            unpause::advise(&mut result);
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
        (self.bound.as_ref()).is_some_and(|bound| bound.session.used_up())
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
        let lifted = bound.session.resume(platform);
        if bound.session.stopped() {
            self.stopped = Some(Stopped::Person);
        }
        lifted
    }

    /// Four lines: the mode and the desktop, the bound window, the current
    /// snapshot number, and whether the session is stopped or paused. A
    /// session that is not on the desktop asked for says so in a line
    /// after the first (see `Desktop::set_aside`). It reads no screen and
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
            if bound.session.stopped() {
                self.stopped = Some(Stopped::Person);
            }
        }
        self.report(unwatched.as_ref())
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
        let state = match self.stopped {
            None if self.used_up() => {
                "used up: the session has taken up every line limits.session_lines allows, so act \
                 is refused until the server restarts"
            }
            None if self.paused() => {
                "paused by the person's own mouse or keyboard, or by input another program \
                 posted; unpause lifts it when the person says so"
            }
            None => "running",
            Some(Stopped::Caller) => "stopped by the caller; resume lifts it",
            Some(Stopped::Person) => {
                "stopped by the person at the machine; only restarting the server continues"
            }
        };
        // The person's stop is the whole story; short of it, a look that
        // failed is why no line will run. Its message can hold OS text.
        let unwatched = match (self.stopped, unwatched) {
            (Some(Stopped::Person), Some(_) | None) | (Some(Stopped::Caller) | None, None) => {
                String::new()
            }
            (Some(Stopped::Caller) | None, Some(error)) => {
                format!("; {}", printable(&error.message))
            }
        };
        format!(
            "mode {}{}{}\n{}window {window}\nsnapshot {snapshot}\n{state}{unwatched}",
            self.mode.as_str(),
            self.own.said(self.bound.is_some()),
            read_only::note(self.read_only),
            self.own.aside()
        )
    }

    /// Makes `observe` and `act` fail with `refused` until `resume`. The
    /// person's stop stays the person's: the caller's own could be lifted.
    pub const fn stop(&mut self) {
        match self.stopped {
            Some(Stopped::Caller) | None => self.stopped = Some(Stopped::Caller),
            Some(Stopped::Person) => {}
        }
    }

    /// Lifts the caller's own stop, and no other kind.
    pub const fn resume(&mut self) {
        match self.stopped {
            Some(Stopped::Caller) | None => self.stopped = None,
            Some(Stopped::Person) => {}
        }
    }

    /// An error while the session is stopped, saying by whom.
    pub fn running(&self) -> Result<(), Error> {
        match self.stopped {
            None => Ok(()),
            Some(Stopped::Caller) => Err(Error::new(
                ErrorCode::Refused,
                "the session is stopped; the tool resume lifts the stop",
            )),
            Some(Stopped::Person) => Err(Error::new(
                ErrorCode::Refused,
                "the person at the machine stopped the session with the stop key; no tool lifts \
                 that stop, and only restarting the server continues",
            )),
        }
    }
}
