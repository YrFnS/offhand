//! `close "App"`: asks the windows of a running app to close, each as the
//! button in its corner does.
//!
//! Whose app it is decides whether the person is asked. On the agent's own
//! desktop every app is one the agent opened, so nobody is. On the person's
//! an app is this session's only when three things are known: a line of the
//! session opened it by the name it is listed under, a process of that name
//! came since that had no window there before, and it was the only such one
//! when the session next read a window, which was a window of it. That one
//! process is remembered. Whatever cannot be told so is asked about: a copy
//! that ran before, one the person started too, an app that opened its window
//! in a process that ran already, and an app of another session.
//!
//! When some windows of the name are of the session's own process, those are
//! closed and the others stay: unasked, unless the process has a window by now
//! that it did not have when it was remembered. The person may have opened
//! that one, as a browser puts all its windows in one process. Otherwise it is
//! every window of the name. The question says how many windows there are and
//! what they are called.
//!
//! Nothing is ended by force, so no work is lost: an app that asks whether to
//! save stays, and the line then fails and says which windows are left. A
//! window that came after the look the person was asked about is not closed,
//! and one that another agent works closes for nobody.

use std::time::Duration;

use super::batch::Session;
use crate::actions::Command;
use crate::config::Limits;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{MadeBy, OpenTarget, Platform, Window, WindowHandle};
use crate::safety::{self, Decision};
use crate::text::{fold, quote};

/// The rest between two looks at the windows that were asked to close.
const REST: Duration = Duration::from_millis(50);

/// The most windows an error or a question names.
const NAMED: usize = 3;

/// An app a line of the session opened on the person's desktop.
#[derive(Debug, Clone)]
pub(super) struct Opened {
    /// Its name, as it is compared.
    app: String,
    /// The processes behind the windows of that name before the line.
    before: Vec<MadeBy>,
}

/// What a session knows of the apps it opened on the person's desktop.
#[derive(Debug, Default)]
pub(super) struct Opens {
    /// Those whose process is not known yet, until a window is read next.
    latest: Vec<Opened>,
    /// The processes that are, each with the windows it had then.
    own: Vec<(MadeBy, Vec<WindowHandle>)>,
}

/// What a `close` line is about to close, as it was when the line came up.
#[derive(Debug)]
pub(super) struct Closing {
    /// The app as the line names it.
    app: String,
    windows: Vec<(Window, MadeBy)>,
    whose: Whose,
}

/// Who opened the windows of a `close` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// The session, all of them.
    Own,
    /// The app is the session's, and some of its windows came later.
    Later,
    Unknown,
}

impl Closing {
    /// What the safety gate says of it.
    pub fn decision(&self, chars: usize) -> Decision {
        let why = match self.whose {
            Whose::Own => return Decision::Allow,
            Whose::Later => format!(
                "closes the windows of {}, which this session opened, and not all of them were \
                 there then",
                quote(&self.app, chars)
            ),
            Whose::Unknown => safety::closes(&self.app),
        };
        let titles = titles(self.windows.iter().map(|(window, _)| window), chars);
        Decision::Confirm(format!("{why} ({}: {titles})", count(self.windows.len())))
    }
}

/// The windows of `windows` that are listed as `app`, which is a folded name.
fn of(windows: Vec<Window>, app: &str) -> impl Iterator<Item = Window> {
    let of = move |window: &Window| !window.app.is_empty() && fold(&window.app) == app;
    windows.into_iter().filter(of)
}

fn count(windows: usize) -> String {
    if windows == 1 {
        "1 window".to_owned()
    } else {
        format!("{windows} windows")
    }
}

fn titles<'a>(windows: impl Iterator<Item = &'a Window>, chars: usize) -> String {
    let mut titles: Vec<_> = windows.map(|window| quote(&window.title, chars)).collect();
    let more = titles.len().saturating_sub(NAMED);
    titles.truncate(NAMED);
    let more = (more > 0).then(|| format!(" and {more} more"));
    titles.join(", ") + &more.unwrap_or_default()
}

impl Session {
    /// The app that `target` opens on the person's desktop in `mode`, with
    /// what runs of it now. None when nobody has to remember it, and where
    /// the windows cannot be listed: `close` then asks.
    pub(super) fn opens(
        &self,
        platform: &mut dyn Platform,
        mode: Mode,
        target: &OpenTarget,
    ) -> Option<Opened> {
        let (Desktop::Person, Mode::Auto | Mode::Drive, OpenTarget::App(name)) =
            (self.desktop, mode, target)
        else {
            return None;
        };
        let app = fold(name);
        let windows = platform.windows().ok()?;
        let made_by = of(windows, &app).map(|window| platform.made_by(window.handle));
        let before = made_by.collect();
        Some(Opened { app, before })
    }

    /// Notes one that `opens` gave, now that it was opened.
    pub(super) fn has_opened(&mut self, opened: Option<Opened>) {
        self.opens.latest.extend(opened);
    }

    /// Called when the session has read its window: the process behind it is
    /// the session's own when it is the only one of its name that came since
    /// a line opened that. Those that lines opened before are over with this,
    /// whatever window it is: a later one may be the person's.
    pub(super) fn knows_own(&mut self, platform: &mut dyn Platform) {
        let latest = std::mem::take(&mut self.opens.latest);
        let (Some(window), false) = (self.window, latest.is_empty()) else {
            return;
        };
        let it = platform.made_by(window);
        let Ok(windows) = platform.windows() else {
            return;
        };
        let known = |by: &MadeBy| matches!(by, MadeBy::Process { .. });
        for Opened { app, before } in latest {
            let of_it = of(windows.clone(), &app).map(|window| window.handle);
            let new = of_it.filter(|&window| !before.contains(&platform.made_by(window)));
            let new: Vec<_> = new.collect();
            let alone = new.iter().all(|&window| platform.made_by(window) == it);
            if alone && !new.is_empty() && before.iter().chain([&it]).all(known) {
                self.opens.own.push((it, new));
            }
        }
    }

    /// The windows that `command` closes, if it is a `close` line.
    /// `invalid_command` when no window is listed under the name, and
    /// `refused` when another agent works one of them.
    pub(super) fn closing(
        &self,
        platform: &mut dyn Platform,
        command: &Command,
    ) -> Result<Option<Closing>, Error> {
        let Command::Close { app } = command else {
            return Ok(None);
        };
        // On the agent's own desktop `open` may have been given another name.
        let started = platform.started(Some(app));
        let name = started.map_or_else(|| app.trim().to_owned(), |started| started.app);
        let mut windows: Vec<_> = of(platform.windows()?, &fold(&name))
            .map(|window| {
                let by = platform.made_by(window.handle);
                (window, by)
            })
            .collect();
        if windows.is_empty() {
            return Err(self.none_to_close(app));
        }
        let had = |by: &MadeBy| self.opens.own.iter().find(|(own, _)| own == by);
        let whose = if self.desktop == Desktop::Own {
            Whose::Own
        } else if windows.iter().any(|(_, by)| had(by).is_some()) {
            windows.retain(|(_, by)| had(by).is_some());
            let then = |(window, by): &(Window, MadeBy)| {
                had(by).is_some_and(|(_, then)| then.contains(&window.handle))
            };
            if windows.iter().all(then) {
                Whose::Own
            } else {
                Whose::Later
            }
        } else {
            Whose::Unknown
        };
        let closing = Closing {
            app: app.clone(),
            windows,
            whose,
        };
        self.unworked(platform, &closing)?;
        Ok(Some(closing))
    }

    /// `refused` when another agent works a window of `closing`. Asked again
    /// after the checks, since a question to the person can stay open for long.
    pub(super) fn unworked(
        &self,
        platform: &mut dyn Platform,
        closing: &Closing,
    ) -> Result<(), Error> {
        let (Some(seat), false) = (&self.stop_key.seat, self.mode == Mode::DryRun) else {
            return Ok(());
        };
        let display = platform.display_number();
        let worked = seat.worked_by_others(display, &mut |of| platform.made_by(of))?;
        let windows = &closing.windows;
        let theirs = worked
            .iter()
            .find(|(of, _)| windows.iter().any(|(window, _)| window.handle == *of));
        theirs.map_or(Ok(()), |(_, agent)| {
            Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "{agent} works a window of {}, so none of them was closed; tell the person",
                    quote(&closing.app, self.limits.snapshot_text_chars)
                ),
            ))
        })
    }

    fn none_to_close(&self, app: &str) -> Error {
        let app = quote(app, self.limits.snapshot_text_chars);
        let why = match self.mode {
            Mode::DryRun => "; a dry run opens nothing, so an `open` line before it brought none",
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                "; an app that was just opened may take a moment to show one"
            }
        };
        Error::new(
            ErrorCode::InvalidCommand,
            format!(
                "no window is listed under the app name {app}, so nothing was closed. `close` \
                 takes the whole name of an app as its windows are listed under{why}"
            ),
        )
    }
}

/// Asks each window of `closing` to close, and waits until they are gone, for
/// `limits.settle_most_millis` at most. `wait` sleeps and looks whether the
/// person stopped or paused the session. `refused` when some are left.
pub(super) fn perform(
    platform: &mut dyn Platform,
    closing: &Closing,
    limits: &Limits,
    wait: &mut dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error>,
) -> Result<(), Error> {
    // The handle can be a new window's by now: only the one that was shown to
    // the gate, and to the person, is asked.
    let mut left: Vec<&(Window, MadeBy)> = closing.windows.iter().collect();
    let there = |platform: &mut dyn Platform, (window, by): &(Window, MadeBy)| {
        *by == platform.made_by(window.handle) && *by != MadeBy::Gone
    };
    left.retain(|window| there(platform, window));
    for (asked, (window, _)) in left.iter().enumerate() {
        match platform.close(window.handle) {
            Err(gone) if gone.code == ErrorCode::StaleRef => {}
            Err(error) if asked == 0 => return Err(error),
            Err(error) => {
                return Err(error.context(format!("{} asked to close before", count(asked))));
            }
            Ok(()) => {}
        }
    }
    let mut time = Duration::from_millis(limits.settle_most_millis.min(limits.wait_millis).into());
    loop {
        left.retain(|window| there(platform, window));
        if left.is_empty() {
            return Ok(());
        }
        if time.is_zero() {
            let titles = titles(
                left.iter().map(|(window, _)| window),
                limits.snapshot_text_chars,
            );
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "{} of {} asked to close and still there: {titles}. An app may first ask \
                     something, such as whether to save, or go on in the background; observe it, \
                     and answer what it asks as the person wants. Nothing was ended by force",
                    count(left.len()),
                    quote(&closing.app, limits.snapshot_text_chars),
                ),
            ));
        }
        let rest = time.min(REST);
        wait(platform, rest)?;
        time -= rest;
    }
}
