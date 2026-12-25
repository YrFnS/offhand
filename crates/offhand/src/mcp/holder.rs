//! The one session an MCP server holds for its whole life: one mode, the
//! windows that `observe` and `act` gave it (see `several`), and whether it
//! is stopped: by the caller, or for good by the person at the machine,
//! whose stop key core's session watches from the first of them on. In
//! drive mode the person's own mouse or keyboard pauses it, and in auto
//! mode its real input, which core's session holds and `unpause` lifts.

use offhand_core::actions::parse_batch;
use offhand_core::agents::{Name, Seat, Session as Listed};
use offhand_core::config::{
    Actions, Apps, Config, Drive, Limits, Marks, Safety, ScreenshotSettings,
};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Filter, Numbered, Picture};
use offhand_core::platform::{CaptureTarget, Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, HALTED, OVERTAKEN, Session, Side};
use serde_json::Value;

use super::{read_only, unpause};
use crate::args::Pick;
use crate::observe::whole;

mod after;
#[cfg(test)]
mod after_tests;
mod beside;
mod named;
#[cfg(test)]
mod named_tests;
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
mod several;
#[cfg(test)]
mod several_tests;
mod stopped;

pub use beside::{Other, other};

/// The core session once it was given a window, which has its windows and
/// the number of its latest snapshot. It has no current window when that
/// one closed.
struct Bound {
    session: Session,
    /// Whether that snapshot says too little, so that a picture is due.
    sparse: bool,
    /// Whether `act` chose the current window and no line ran on it yet
    /// (`after`), or another agent works it: with one window alone, only
    /// then may the next `observe` name another.
    on_trial: bool,
    /// Whether the session was made for its first window (see `unbind`).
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
    marks: Marks,
    /// The apps that the agent is not told of.
    apps: Apps,
    bound: Option<Bound>,
    /// The stop of the caller and of the person's key (see `stopped`), and
    /// the count of lines: this session's alone, or shared with the one on
    /// the other desktop (see `beside`).
    side: Side,
    /// It as one agent of the list on this computer. None for one that
    /// cannot act.
    seat: Option<Seat>,
    /// The name the session goes by (see `named`).
    named: Option<Name>,
    /// Whether the reply now being written is owed a picture.
    owed: bool,
    /// The elements whose numbers go on that picture. None when nobody asked
    /// for numbers.
    numbered: Option<Vec<Numbered>>,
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
            marks: config.marks.clone(),
            apps: config.apps.clone(),
            bound: None,
            side: Side::default(),
            seat: None,
            named: None,
            owed: false,
            numbered: None,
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
    /// number, its text form and its JSON form. That window is the current
    /// one from then on, until another is named, or until lines of `act`
    /// open one and look in it. Naming none reads the current one again, and
    /// is `stale_ref` once that is gone, also when a new window has its
    /// handle. One more than `limits.session_windows` allows is `refused`.
    /// With `from` it is a piece of the text of one element of the current
    /// window, and the snapshot stays the current one.
    pub fn observe(
        &mut self,
        platform: &mut dyn Platform,
        pick: &Pick,
        filter: &Filter,
    ) -> Result<(u64, String, Value), Error> {
        self.running()?;
        let text_of = whole::asked(filter)?;
        self.let_go_of_closed(platform, pick)?;
        let bound_to = self.bound.as_ref().and_then(Bound::handle);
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
        if bound.handle() != Some(window.handle) {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "the number is of another window than the one named here; observe this one \
                 without `from` first",
            ));
        }
        let piece = bound.session.text(platform, id, from)?;
        let (text, data) = whole::print(window, &piece, &self.limits);
        Ok((bound.session.number(), text, data))
    }

    /// Notes whether the reply to the `observe` that just worked is owed a
    /// picture: the caller `asked` for one, or the snapshot says too little.
    /// With `numbers`, those of the elements that this filter listed are drawn
    /// on it, and it is asked for by that too.
    pub fn owe_picture(&mut self, asked: bool, numbers: Option<&Filter>) {
        let bound = self.bound.as_ref();
        self.owed = asked || numbers.is_some() || bound.is_some_and(|bound| bound.sparse);
        self.numbered = numbers.map(|filter| {
            let numbered = bound.map(|bound| bound.session.numbered(filter));
            numbered.unwrap_or_default()
        });
    }

    /// Whether the picture just made was asked for with numbers.
    pub const fn draws_numbers(&self) -> bool {
        self.numbered.is_some()
    }

    /// Whether the reply now being written is owed a picture. It is asked
    /// once for a reply: the answer after that is no.
    pub const fn owes_picture(&mut self) -> bool {
        std::mem::replace(&mut self.owed, false)
    }

    /// A picture of the session's window whose base64 text holds at most
    /// `room` bytes. It is of the session's current window and of nothing
    /// else on screen, and it is made in memory. No pixel of it is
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
        let window = bound.handle().ok_or_else(own::no_window)?;
        let captured = platform.capture(CaptureTarget::Window(window))?;
        let numbered = self.numbered.as_deref().unwrap_or_default();
        let picture = Picture::fitting(&captured, self.screenshot.side_pixels, room, numbered)?;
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
            Some(bound) => bound.run(platform, snapshot, &batch, &mut self.own),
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
        self.leaves(platform);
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

    /// Four lines: the mode and the desktop, the current window, the latest
    /// snapshot number, and whether the session is stopped or paused, and
    /// before the last its number in the list of agents, once it acts, after
    /// its name and those of other sessions, where there are any. Each
    /// other window of the session has a line after the current one's. A
    /// session that is not on the desktop asked for says so in a line
    /// after the first (see `Desktop::set_aside`), and one in auto mode
    /// whether it may use real input. It reads no screen and
    /// looks at no key: of the person's stop it knows what the last
    /// `observe`, `act` or `status_after_look` saw.
    pub fn status(&self) -> String {
        self.report(None, &[])
    }

    /// `status`, after the bound session has looked at its stop key, so a
    /// stop the person made while no call was in progress is reported, and
    /// has let go of windows that closed. It reads no screen either. When
    /// the key cannot be watched, the last line says so after what it says
    /// anyway.
    pub fn status_after_look(&mut self, platform: &mut dyn Platform) -> String {
        self.look_for_watch(platform);
        let mut unwatched = None;
        if let Some(bound) = &mut self.bound {
            unwatched = bound.session.may_act(platform).err();
            bound.session.let_go_of_closed(platform);
        }
        // The caller's own stop is said as what it is, and is no key that
        // cannot be watched.
        let key = |why: &&Error| ![HALTED, OVERTAKEN].contains(&&*why.message);
        self.leaves(platform);
        let names = self.others_named(platform);
        self.report(unwatched.as_ref().filter(key), &names)
    }

    fn report(&self, unwatched: Option<&Error>, names: &[Listed]) -> String {
        let window = self.windows();
        let snapshot = self.bound.as_ref().map_or_else(
            || "none".to_owned(),
            |bound| bound.session.number().to_string(),
        );
        format!(
            "mode {}{}{}\n{}{}window {window}\nsnapshot {snapshot}\n{}{}{}",
            self.mode.as_str(),
            self.own.said(self.bound.is_some()),
            read_only::note(self.read_only),
            self.own.aside(),
            self.real_input(),
            self.names_said(names),
            self.place(),
            self.state(unwatched)
        )
    }
}
