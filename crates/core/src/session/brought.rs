//! Which window an `open` line brought.
//!
//! It is a window of the app that `open` started: a new one, or, when the
//! app has none more than before, the one it brought back. That one is told
//! by the front it took since, or by the start having handed over to the
//! copy that runs (`Platform::started`), once the time for a new window is
//! up. Nothing else counts: a line must never act in the window of an app
//! opened earlier because this one is slow, so with no such window, with
//! several and with another app's alone the session is given none.
//!
//! An app may show a window that closes again before its real one comes.
//! When that happens while a line looks in it, the window of the same app
//! that is new since the `open` takes its place (see `taken_over`).

use std::fmt::Write;
use std::time::Duration;

use super::batch::Session;
use super::own_desktop::no_window;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{OpenTarget, Platform, Started, Window};
use crate::text::{fold, quote};

/// The rest between two looks for the window.
const REST: Duration = Duration::from_millis(50);

/// The most characters of what an `open` line named an error repeats.
const SAID_CHARS: usize = 80;

/// Which one of the windows an `open` line brought, one at least, a session
/// may have: the only one, or the one its caller named beforehand. An error
/// is what the line that needs the window stops with.
pub type ChooseWindow<'a> = dyn FnMut(&dyn Platform, Vec<Window>) -> Result<Window, Error> + 'a;

/// What the last `open` line named.
#[derive(Debug, Clone)]
pub(super) struct Opened {
    what: String,
    /// The windows there were before it. None when nobody looked, and then
    /// none of its app's is known to be an old one.
    before: Option<Vec<Window>>,
}

impl Opened {
    pub(super) fn new(what: &str, before: Option<Vec<Window>>) -> Self {
        Self {
            what: what.to_owned(),
            before,
        }
    }
}

/// What a session keeps of the windows its lines open.
#[derive(Debug, Default)]
pub(super) struct Opening {
    /// None while no `open` line ran, and after one that failed.
    pub(super) opened: Option<Opened>,
    /// Whether an `open` line ran since the caller was last shown a window,
    /// or one was taken for it.
    pub(super) unseen: bool,
    /// Set by a look that met a window that was gone: until when it had
    /// time.
    pub(super) gone: Option<Duration>,
    /// Until when the next look has time, in the place of its own limit:
    /// it goes on with one that met such a window.
    pub(super) until: Option<Duration>,
}

/// How sure one must be of a window the app had before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Old {
    /// It took the front.
    InFront,
    /// The start handed over to the app, which showed no new one.
    HandedOver,
    /// None is taken.
    Never,
}

impl Session {
    /// Whether an `open` line ran since the caller was last shown a window,
    /// and no line looked in the one it brought. The session's own is then
    /// not the one its caller may think it is.
    pub const fn opened_unseen(&self) -> bool {
        self.opening.unseen
    }

    /// Says that the caller was shown the session's window with what it is
    /// called, as `observe` does, so that a name may be looked for there
    /// again. `settle` does not say it: what it reads may be told in part.
    pub(crate) const fn window_shown(&mut self) {
        self.opening.unseen = false;
    }

    /// The windows there are before an `open` line, to tell its own from.
    pub(super) fn before_open(
        &mut self,
        platform: &mut dyn Platform,
    ) -> Result<Vec<Window>, Error> {
        let closed = self.let_go_of_closed(platform);
        // The one window of a session is kept there. Here another comes.
        if self.window.is_some_and(|window| closed.contains(&window)) {
            self.unbind();
        }
        platform.windows()
    }

    /// Makes the window the last `open` line brought the session's current
    /// one, once it is there: it is looked for during
    /// `limits.settle_most_millis`. The one it had stays one of its windows,
    /// when it may have more than one. When it fails, as with `refused` when
    /// that would be one too many, the current one is the one it was.
    pub fn take_opened(
        &mut self,
        platform: &mut dyn Platform,
        choose: &mut ChooseWindow<'_>,
    ) -> Result<(), Error> {
        let most = self.limits.settle_most_millis.min(self.limits.wait_millis);
        let until = self.now() + Duration::from_millis(most.into());
        self.window_brought(platform, choose, until, Old::HandedOver)
    }

    /// Whether the line that just stopped can go on in another window: the
    /// one it looked in closed, and before the look's time is up a window of
    /// the same app is there that is new since the `open`. The session then
    /// has that window, and the next look the time that is left.
    pub(super) fn taken_over(
        &mut self,
        platform: &mut dyn Platform,
        choose: &mut ChooseWindow<'_>,
    ) -> bool {
        let Some(until) = self.opening.gone.take() else {
            return false;
        };
        let taken = self.now() < until
            && (self.window_brought(platform, choose, until, Old::Never)).is_ok();
        self.opening.until = taken.then_some(until);
        taken
    }

    fn window_brought(
        &mut self,
        platform: &mut dyn Platform,
        choose: &mut ChooseWindow<'_>,
        until: Duration,
        old: Old,
    ) -> Result<(), Error> {
        let opened = self.opening.opened.clone().ok_or_else(no_window)?;
        match self.mode {
            Mode::DryRun => {
                return Err(Error::new(
                    ErrorCode::StaleRef,
                    "a dry run opens nothing, so there is no window to look in for this line",
                ));
            }
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {}
        }
        loop {
            let late = self.now() >= until;
            // A start is known to have handed over only once a new window
            // had its time to come.
            let old = if late || old != Old::HandedOver {
                old
            } else {
                Old::InFront
            };
            let found = platform.windows().and_then(|windows| {
                let theirs = theirs(&windows, &opened, platform.started(None), old);
                if theirs.is_empty() {
                    return Err(self.none_came(&opened.what, &windows));
                }
                Ok((choose(platform, theirs)?, windows))
            });
            match found {
                Ok((window, windows)) => {
                    // `taken_over` asks for no old one: the current one closed
                    // then, and takes no room.
                    if self.windows.most == 1 || old == Old::Never {
                        self.unbind();
                    }
                    self.may_have(window.handle)?;
                    self.forget();
                    self.bind_to(&window)?;
                    self.knows_own(platform);
                    // The caller read nothing of it yet; 0 is of no snapshot.
                    self.windows.unread |= self.number != 0;
                    self.opening.unseen = false;
                    if let Some(opened) = &mut self.opening.opened {
                        opened.before.get_or_insert(windows);
                    }
                    return Ok(());
                }
                Err(error) if late => return Err(error),
                Err(_) => self.rest(platform, REST)?,
            }
        }
    }

    /// What a line stops with when none of `windows` is one that `what`
    /// brought. The windows of the agent's own desktop are of apps the
    /// session opened, so they are named; the person's are not.
    fn none_came(&self, what: &str, windows: &[Window]) -> Error {
        let what = quote(what, SAID_CHARS);
        let mut said = format!(
            "no window that `open {what}` brought can be told from the others, so nothing after \
             that line was done"
        );
        match self.desktop {
            Desktop::Person => {}
            Desktop::Own if windows.is_empty() => said.push_str("; there is no window yet"),
            Desktop::Own => said.push_str("; the windows there"),
        }
        for (at, window) in windows.iter().enumerate() {
            if self.desktop == Desktop::Person {
                break;
            }
            let chars = self.limits.snapshot_text_chars;
            let (app, title) = (quote(&window.app, chars), quote(&window.title, chars));
            let before = if at == 0 { ": " } else { ", " };
            // Writing to a String cannot fail.
            let _ = write!(said, "{before}{} {app} {title}", window.handle.0);
        }
        Error::new(ErrorCode::StaleRef, said)
    }
}

/// Those among `windows` that `opened` may have brought, where the platform
/// says that it `started` something.
fn theirs(windows: &[Window], opened: &Opened, started: Option<Started>, old: Old) -> Vec<Window> {
    let ended = started.as_ref().is_some_and(|started| started.ended);
    let alone = started.as_ref().is_some_and(|started| started.alone);
    // shortcut: where the platform cannot say what it started, on the
    // person's desktop, an app counts only when it is listed under the very
    // name `open` was given; have `open` there note the program, as it does
    // on the agent's own desktop, once agents open apps of other names.
    let app = started
        .map(|started| started.app)
        .or_else(|| match OpenTarget::of(&opened.what) {
            Ok(OpenTarget::App(name)) => Some(name),
            Ok(OpenTarget::Address(_) | OpenTarget::Folder(_)) | Err(_) => None,
        });
    let is_its = |window: &&Window| {
        alone || (app.as_ref()).is_some_and(|app| fold(&window.app) == fold(app))
    };
    let its: Vec<&Window> = windows.iter().filter(is_its).collect();
    let Some(before) = &opened.before else {
        return its.into_iter().cloned().collect();
    };
    let was = |window: &Window| {
        let same = |old: &&Window| old.handle == window.handle && old.app == window.app;
        before.iter().find(same)
    };
    let new = |window: &&&Window| was(window).is_none();
    let came_forward =
        |window: &&&Window| window.focused && was(window).is_some_and(|old| !old.focused);
    let mut found: Vec<_> = its.iter().filter(new).copied().collect();
    if found.is_empty() && old != Old::Never {
        found = its.iter().filter(came_forward).copied().collect();
    }
    if found.is_empty() && old == Old::HandedOver && ended {
        found = its;
    }
    found.into_iter().cloned().collect()
}
