//! What `act` adds to its answer: the window as its lines left it, under
//! the number the next `act` takes, so that a caller need not spend a call
//! on `observe` after every `act`. agent-desktop's actions answer with a
//! snapshot when they are asked to wait for something; no code of it is
//! here.
//!
//! On the agent's own desktop the first `act` opens the app and there is no
//! window yet. The one it opened is then the session's, as if `observe` had
//! chosen it, but only on trial: a program can show a window that goes
//! again before its real one comes, and the caller did not choose it. So
//! the next `observe` may still name another, until a line ran on it. A
//! `wait` or an `open` line is not one.

use offhand_core::actions::Command;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Filter, after};
use offhand_core::platform::{Platform, Window};
use offhand_core::session::{BatchResult, Screen, Session, needs_no_window};
use std::time::Duration;

use super::Holder;
use crate::args::Pick;
use crate::mcp::tools::coded;
use crate::window_form;

/// How long to wait before the windows are listed again, while the one an
/// `open` line brings is not there.
const LIST_PAUSE: Duration = Duration::from_millis(50);

impl Holder {
    /// The lines `act` ends its answer with once `result` is in: the window
    /// as it reads now, or that it reads as before. None when nothing can
    /// have changed, when `limits.act_window_chars` is 0, and when the
    /// session is stopped or has no window to read.
    ///
    /// With `text`, a batch that ran to its end is answered with the
    /// elements that hold it alone, whether they changed or not. When none
    /// does, and after a line that stopped the batch, the caller has to see
    /// where it is, so the answer is the one without `text`.
    pub fn after(
        &mut self,
        platform: &mut dyn Platform,
        result: &BatchResult,
        text: Option<&str>,
    ) -> Option<String> {
        let text = text.filter(|_| result.stopped.is_none());
        let looks = match self.mode {
            Mode::DryRun => false,
            Mode::Background | Mode::Drive => may_have_moved(result) || text.is_some(),
        };
        if !looks || self.limits.act_window_chars == 0 || self.running().is_err() {
            return None;
        }
        let read = self.read_after(platform, text);
        let session = self.bound.as_ref().map(|bound| &bound.session);
        if (session.or(self.own.opening.as_ref())).is_some_and(Session::stopped) {
            self.stopped = Some(super::Stopped::Person);
        }
        if read.is_err() && self.bound.as_ref().is_some_and(|bound| bound.on_trial) {
            self.unbind();
        }
        let said = |error| format!("the window was not read: {}", coded(&error));
        Some(read.transpose()?.unwrap_or_else(said))
    }

    /// None when an `open` line brought no window that is the one to read.
    fn read_after(
        &mut self,
        platform: &mut dyn Platform,
        text: Option<&str>,
    ) -> Result<Option<String>, Error> {
        if self.bound.is_none() {
            let Some(window) = self.opened_window(platform)? else {
                return Ok(None);
            };
            let bound = self.bind(&window)?;
            self.bound = Some(super::Bound {
                on_trial: true,
                ..bound
            });
        }
        let chars = self.limits.act_window_chars;
        let Some(bound) = &mut self.bound else {
            return Err(super::own::no_window());
        };
        let was = bound.number;
        let settled = match text {
            // What it holds off screen is asked for too, as it is now.
            Some(_) => bound.session.settle(platform)?,
            None => bound.session.settle_on_screen(platform)?,
        };
        bound.number = settled.number;
        let asked = Filter {
            text: text.map(str::to_owned),
            ..Filter::default()
        };
        let asked = (text.is_some())
            .then(|| settled.snapshot.view(&asked, &self.limits))
            .transpose()?
            .filter(|view| !view.elements().is_empty())
            .map(|view| view.to_text());
        if settled.same {
            if let Some(asked) = asked {
                let asked = asked.trim_end();
                return Ok(Some(format!("snapshot {was} still holds\n{asked}")));
            }
            let what = if settled.on_screen_only {
                "what is on screen, password fields aside, reads as before; observe reads the rest"
            } else {
                "the window reads as before"
            };
            return Ok(Some(format!("snapshot {was} still holds: {what}")));
        }
        bound.sparse = settled
            .snapshot
            .says_too_little(self.screenshot.few_elements);
        self.owed = bound.sparse && asked.is_none();
        // The title is as new as the rest: a page has another than the one
        // before it. The window's own part is the last of a snapshot.
        let mut parts = settled.snapshot.elements().iter();
        let own = parts.rfind(|element| element.depth == 0);
        if let Some(root) = own.filter(|root| !root.name.is_empty()) {
            bound.window.title.clone_from(&root.name);
        }
        let all = Filter::default();
        let now = settled.snapshot.view(&all, &self.limits)?;
        let before = (settled.before.as_ref())
            .map(|before| before.view(&all, &self.limits))
            .transpose()?;
        let shown =
            asked.unwrap_or_else(|| after(&now, before.as_ref().map(|view| (was, view)), chars));
        Ok(Some(format!(
            "snapshot {}\nwindow {}\n{}",
            settled.number,
            window_form::text(&bound.window, self.limits.snapshot_text_chars),
            shown.trim_end()
        )))
    }

    /// The window the session's `open` line brought, on the agent's own
    /// desktop: the one of the app it named, or else the only one there.
    /// It may be slow to come, so it is waited for as long as a window is
    /// to come to rest. None when there is none by then, or several and
    /// none by that name: `observe` names them.
    fn opened_window(&mut self, platform: &mut dyn Platform) -> Result<Option<Window>, Error> {
        // Only a session on the agent's own desktop notes one.
        let Some(app) = self.own.opened.take() else {
            return Ok(None);
        };
        let most = (self.limits.settle_most_millis).min(self.limits.wait_millis);
        let most = Duration::from_millis(most.into());
        let mut waited = Duration::ZERO;
        loop {
            let windows = platform.windows()?;
            if let Ok(window) = self.brought(platform, Some(&app), windows) {
                return Ok(Some(window));
            }
            if waited >= most {
                return Ok(None);
            }
            if let Some(opening) = &mut self.own.opening {
                opening.rest(platform, LIST_PAUSE)?;
            }
            waited += LIST_PAUSE;
        }
    }

    /// Lets go of a window the session has only on trial, when `pick` asks
    /// for another or it is gone: `observe` then chooses anew.
    pub(super) fn end_trial(&mut self, platform: &mut dyn Platform, pick: &Pick) {
        let Some(handle) = (self.bound.as_ref())
            .filter(|bound| bound.on_trial)
            .map(|bound| bound.window.handle)
        else {
            return;
        };
        let gone =
            matches!(platform.focused(handle), Err(error) if error.code == ErrorCode::StaleRef);
        let same = match pick {
            Pick::Keyboard => true,
            Pick::Handle(named) => *named == handle,
            Pick::App(_) | Pick::Title(_) => (platform.windows())
                .and_then(|windows| self.choose(pick, platform, windows))
                .is_ok_and(|chosen| chosen.handle == handle),
        };
        if gone || !same {
            self.unbind();
        }
    }
}

/// Whether the window may read otherwise than the caller was last shown it:
/// a line acted or may have, a `wait` ran, or a line was refused because
/// the window does.
fn may_have_moved(result: &BatchResult) -> bool {
    let stale =
        (result.stopped.as_ref()).is_some_and(|stop| stop.error.code == ErrorCode::StaleRef);
    stale || result.began || (result.done > 0 && result.screen != Screen::Already)
}

/// Whether one of the lines of `batch` that ran, as `result` says, was for
/// the session's window: any but those that run with no window too, and a
/// `wait "text"`, which only reads one.
pub(super) fn used_window(batch: &[Command], result: &BatchResult) -> bool {
    let windowless =
        |line: &Command| needs_no_window(line) || matches!(line, Command::WaitFor { .. });
    !batch.iter().take(result.done).all(windowless)
}
