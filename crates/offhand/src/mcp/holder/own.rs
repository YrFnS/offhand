//! The server's session on the agent's own desktop.
//!
//! That desktop starts empty, so there the session opens its app before it
//! has a window: `act` runs the lines that need none (`open`, `wait`,
//! `confirm`) in a core session with no window, against snapshot 0, and the
//! first `observe` that works gives that same session its window. On the
//! person's desktop nothing changes: before the first `observe`, `act`
//! answers that no snapshot is current.

use offhand_core::actions::Command;
use offhand_core::config::{Config, Watch};
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Platform, Window};
use offhand_core::session::{BatchResult, Session};
use offhand_core::text::printable;

use super::{Bound, Holder, Stopped};
use crate::args::Pick;
use crate::observe::{Advice, choose_opened};
use crate::window_form;

/// The desktop a server's session works on, and the core session while it
/// has no window: one that has run lines on the agent's own desktop before
/// it was given any, or that let go of the one it had.
#[derive(Default)]
pub(super) struct Own {
    pub(super) desktop: Desktop,
    pub(super) opening: Option<Session>,
    /// What the last `open` line named, for `after` to find its window by.
    pub(super) opened: Option<String>,
    /// What `status` says of a session that is not on the desktop asked
    /// for (see `Desktop::set_aside`).
    aside: Option<&'static str>,
    /// Whether the person is shown the agent's own desktop, once the
    /// server has made its platform there.
    shown: Option<Shown>,
    /// How the watch window is made, once the first `open` asks for it.
    watch: Watch,
}

impl Own {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            watch: config.watch.clone(),
            ..Self::default()
        }
    }

    /// What the mode line of `status` says after the mode: the desktop,
    /// and how to begin on the agent's own while no window is `bound`.
    pub(super) fn said(&self, bound: bool) -> String {
        let begin = match (self.desktop, bound) {
            (Desktop::Own, false) => {
                ", which starts empty: `open` an app with act, snapshot 0, which answers with \
                 its window"
            }
            (Desktop::Own, true) | (Desktop::Person, true | false) => "",
        };
        format!(" on {}{begin}", self.desktop.named())
    }

    /// The line `status` puts after the mode line for a session that is
    /// not on the desktop asked for, or for one on the agent's own that
    /// says whether the person is shown it, and nothing for any other.
    pub(super) fn aside(&self) -> String {
        let aside = self.aside.map(str::to_owned);
        let shown = self.shown.as_ref().map(|shown| printable(&shown.said()));
        let lines = aside.into_iter().chain(shown);
        lines.map(|said| format!("{said}\n")).collect()
    }
}

/// An MCP caller has no `offhand windows` and no `--window`: it has the
/// argument `window`, and the handles the message lists.
const SEVERAL: &str = "; pass one of these handles as `window`";

impl Own {
    /// How `observe` ends its error when no window among `windows`, the
    /// ones on the session's desktop, is the one asked for. On the agent's
    /// own desktop it says how to begin while nothing is open there, and
    /// after that names the windows that are, each as `offhand windows`
    /// prints one, with at most `chars` characters of a name or a title,
    /// and an error cuts a message that is too long: they are the windows
    /// of apps the session opened itself. On the person's desktop it adds
    /// nothing: the titles of the person's other windows are no answer to
    /// a call that asked for one app.
    fn none_fits(&self, windows: &[Window], chars: usize) -> String {
        match self.desktop {
            Desktop::Person => String::new(),
            Desktop::Own if windows.is_empty() => {
                "; the agent's own desktop starts empty and has no window yet: call act with \
                 snapshot 0 and the line `open \"App Name\"` first, which answers with its \
                 window"
                    .to_owned()
            }
            Desktop::Own => {
                let named: Vec<String> = windows
                    .iter()
                    .map(|window| window_form::text(window, chars))
                    .collect();
                format!(
                    "; the windows on the agent's own desktop, each as its handle, its app and \
                     its title: {}",
                    named.join(", ")
                )
            }
        }
    }
}

/// What a holder answers when it has no bound window where it just made
/// one, which does not happen.
pub(super) fn no_window() -> Error {
    Error::new(ErrorCode::StaleRef, "no window is bound; observe first")
}

impl Holder {
    /// Puts the server's session on the desktop of a run in its mode:
    /// `chosen`, which `--desktop` named, or with none `default`, the
    /// setting (see `Desktop::of_run`). Call it after `read_only`, which
    /// sets the mode.
    pub fn on_desktop(mut self, chosen: Option<Desktop>, default: Desktop) -> Result<Self, Error> {
        self.own.desktop = Desktop::of_run(chosen, default, self.mode)?;
        self.own.aside = Desktop::set_aside(chosen, default, self.mode);
        Ok(self)
    }

    /// Records whether the person is shown the agent's own desktop, as
    /// the platform made for it answered, for `status` to say.
    pub fn shown(&mut self, shown: Option<Shown>) {
        self.own.shown = shown;
    }

    /// Has `platform` show the person the agent's own desktop when they
    /// are to be shown it from the first `open` on and `batch` holds that
    /// one, or lines for a window that came there without one.
    /// A watch window that cannot be made stops no line: `status` says why
    /// there is none, and posted input is refused without one.
    pub(super) fn show_to_person(&mut self, platform: &mut dyn Platform, batch: &[Command]) {
        let opens = |command: &Command| matches!(command, Command::Open { .. });
        let used = self.bound.is_some() || batch.iter().any(opens);
        if used && self.own.shown == Some(Shown::AtFirstOpen) {
            let made = platform.show_to_person(&self.own.watch);
            self.own.shown = Some(Shown::made(made));
        }
    }

    /// Asks `platform` whether the person is shown the agent's own desktop
    /// at this moment, so that `status` says what is true now and not what
    /// was when the server started: a watch window that was there and is
    /// not is lost, and one that is back is shown again.
    pub(super) fn look_for_watch(&mut self, platform: &mut dyn Platform) {
        if let Some(shown) = self.own.shown.take() {
            self.own.shown = Some(shown.now(platform.shown_to_person()));
        }
    }

    /// The desktop the platform of this server is made for.
    pub const fn desktop(&self) -> Desktop {
        self.own.desktop
    }

    /// The one window among `windows` that `pick` names. None or several
    /// is `invalid_args`, and the message says what to pass next. On the
    /// agent's own desktop no window has the keyboard, so a caller that
    /// names none there means the only one.
    pub(super) fn choose(
        &self,
        pick: &Pick,
        platform: &dyn Platform,
        windows: Vec<Window>,
    ) -> Result<Window, Error> {
        let none = (self.own).none_fits(&windows, self.limits.snapshot_text_chars);
        let advice = Advice {
            none: &none,
            several: SEVERAL,
        };
        if let (Desktop::Own, Pick::Keyboard, [only]) = (self.own.desktop, pick, &*windows) {
            return Ok(only.clone());
        }
        choose_opened(pick, platform, windows, &advice)
    }

    /// The core session that has run lines already, or a new one with no
    /// window, set up as the server's.
    pub(super) fn session(&mut self) -> Result<Session, Error> {
        if let Some(opening) = self.own.opening.take() {
            return Ok(opening);
        }
        let (rules, limits) = (self.rules.clone(), self.limits.clone());
        Session::unbound(self.mode, rules, limits, self.actions.clone())
            .with_confirmation(&self.safety)
            .with_person(&self.drive)
            .with_seat(self.seat.clone())
            .on_desktop(self.own.desktop)
    }

    /// The session, given `window` for good.
    pub(super) fn bind(&mut self, window: &Window) -> Result<Bound, Error> {
        let new = self.own.opening.is_none();
        let mut session = self.session()?;
        session.bind_to(window)?;
        Ok(Bound {
            window: window.clone(),
            session,
            number: 0,
            sparse: false,
            on_trial: false,
            new,
        })
    }

    /// Undoes a binding whose first read failed, or one to a window that
    /// is not to be worked, so the next `observe` chooses anew. A session
    /// that was there before keeps what it counted and what it saw of the
    /// person; on the person's desktop a new one is dropped, as it always
    /// was.
    pub(super) fn unbind(&mut self) {
        let Some(mut bound) = self.bound.take() else {
            return;
        };
        match self.own.desktop {
            Desktop::Person if bound.new && !bound.on_trial => {}
            Desktop::Person | Desktop::Own => {
                bound.session.unbind();
                self.own.opening = Some(bound.session);
            }
        }
    }

    /// `act` before a window is bound.
    pub(super) fn act_unbound(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        batch: &[Command],
    ) -> Result<BatchResult, Error> {
        match self.own.desktop {
            // Core's session exists once a window is bound. Before that the
            // answer is the one it gives a batch with no current snapshot.
            Desktop::Person => Err(Error::new(
                ErrorCode::StaleRef,
                "no snapshot is current; observe first",
            )),
            Desktop::Own => {
                let mut session = self.session()?;
                let opened = batch.iter().rev().find_map(|line| {
                    let Command::Open { what } = line else {
                        return None;
                    };
                    Some(what.clone())
                });
                let mut found = None;
                let mut window = |platform: &mut dyn Platform| {
                    let windows = platform.windows()?;
                    let window = self.brought(platform, opened.as_deref(), windows)?;
                    found = Some(window.clone());
                    Ok(window)
                };
                let result = session.run_opening(platform, snapshot, batch, &mut window);
                if session.stopped() {
                    self.stopped = Some(Stopped::Person);
                }
                if let Some(window) = found
                    && session.bound()
                {
                    let used = |ran: &BatchResult| super::after::used_window(batch, ran);
                    self.bound = Some(Bound {
                        window,
                        session,
                        number: 0,
                        sparse: false,
                        on_trial: !result.as_ref().is_ok_and(used),
                        new: false,
                    });
                } else {
                    self.own.opening = Some(session);
                    self.own.opened = opened;
                }
                result
            }
        }
    }

    /// The one window among `windows` that an `open` line brought: that of
    /// the app it named, or else the only one there.
    pub(super) fn brought(
        &self,
        platform: &dyn Platform,
        app: Option<&str>,
        windows: Vec<Window>,
    ) -> Result<Window, Error> {
        let pick = app.map_or(Pick::Keyboard, |app| Pick::App(app.to_owned()));
        if let [only] = &*windows {
            return Ok(only.clone());
        }
        self.choose(&pick, platform, windows)
    }
}
