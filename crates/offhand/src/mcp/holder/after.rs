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
//! the next `observe` may still name another, also where a session has one
//! window alone, until a line ran on it. A `wait` or an `open` line is not
//! one.

use offhand_core::actions::Command;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Filter, after};
use offhand_core::platform::{Platform, Window};
use offhand_core::session::{BatchResult, Screen, needs_no_window};

use super::own::{SEVERAL, only};
use super::{Bound, Holder};
use crate::act_text::EARLY;
use crate::mcp::tools::coded;
use crate::window_form;

impl Holder {
    /// The lines `act` ends its answer with once `result` is in: the window
    /// as it reads now, or that it reads as before. None when nothing can
    /// have changed, when `limits.act_window_chars` is 0, and when the
    /// session is stopped or has no window to read.
    ///
    /// With `text`, a batch that ran to its end is answered with the
    /// elements that hold it alone, whether they changed or not and whatever
    /// that limit is. When none does the answer says so, before the one
    /// without `text`, since the caller then has to see where it is. After
    /// a line that stopped the batch it is the one without `text`.
    pub fn after(
        &mut self,
        platform: &mut dyn Platform,
        result: &BatchResult,
        text: Option<&str>,
    ) -> Option<String> {
        let text = text.filter(|_| result.stopped.is_none());
        let looks = match self.mode {
            Mode::DryRun => false,
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                may_have_moved(result) || text.is_some()
            }
        };
        let told = self.limits.act_window_chars > 0 || text.is_some();
        if !looks || !told || self.running().is_err() {
            return None;
        }
        let read = self.read_after(platform, text, result.began);
        if read.is_err() && self.bound.as_ref().is_some_and(|bound| bound.on_trial) {
            self.unbind();
        }
        let said = |error| format!("the window was not read: {}", coded(&error));
        Some(read.transpose()?.unwrap_or_else(said))
    }

    /// None when an `open` line brought no window that is the one to read.
    /// `acted`: a line did something, and a window in which little more than
    /// the focus moved may have been read too early, which the answer says.
    fn read_after(
        &mut self,
        platform: &mut dyn Platform,
        text: Option<&str>,
        acted: bool,
    ) -> Result<Option<String>, Error> {
        self.take_opened(platform)?;
        let chars = self.limits.act_window_chars;
        let bound = self.bound.as_mut();
        let Some((mut window, bound)) =
            bound.and_then(|bound| Some((bound.session.current()?.clone(), bound)))
        else {
            let said = "no window was read, so nobody looked for the text";
            return Ok(text.map(|_| said.to_owned()));
        };
        let session = &bound.session;
        let (was, unseen) = (session.number(), session.opened_unseen());
        let settled = match text {
            // What it holds off screen is asked for too, as it is now.
            Some(_) => bound.session.settle(platform)?,
            None => bound.session.settle_on_screen(platform)?,
        };
        let early = acted && settled.early();
        let asked = Filter {
            text: text.map(str::to_owned),
            ..Filter::default()
        };
        let asked = (text.is_some())
            .then(|| settled.snapshot.view(&asked, &self.limits))
            .transpose()?;
        let missed = (asked.as_ref()).is_some_and(|view| view.elements().is_empty());
        let asked = asked.map(|view| view.to_text());
        // With no element it is what the search did not see, if anything.
        let (asked, not_seen) = if missed {
            (None, asked.unwrap_or_default())
        } else {
            (asked, String::new())
        };
        // Whatever else is answered: nobody may take it for the window that
        // `open` brought. A name is refused here until `observe` too.
        let aside = |window: &Window| {
            let window = window_form::text(window, self.limits.snapshot_text_chars);
            let that_one = if self.limits.session_windows > 1 {
                "observe that one, or name what is in it"
            } else {
                "name what is in that one"
            };
            let said = format!(
                "this is window {window}, not one that the last `open` brought: {that_one} in \
                 the same act as its `open` line, and observe before a name of this one"
            );
            unseen.then_some(said)
        };
        if settled.same {
            let aside = aside(&window).map(|said| format!("; {said}"));
            let aside = aside.unwrap_or_default();
            if let Some(asked) = asked {
                let asked = asked.trim_end();
                return Ok(Some(format!("snapshot {was} still holds{aside}\n{asked}")));
            }
            let what = if settled.on_screen_only {
                "what is on screen, password fields aside, reads as before; observe reads the rest"
            } else if missed {
                "no element holds the text, and the window reads as before"
            } else {
                "the window reads as before"
            };
            let said = format!("snapshot {was} still holds: {what}{aside}\n{not_seen}");
            return Ok(Some(said.trim_end().to_owned()));
        }
        bound.sparse = settled
            .snapshot
            .says_too_little(self.screenshot.few_elements);
        self.owed = bound.sparse && asked.is_none() && chars > 0;
        // The title is as new as the rest: a page has another than the one
        // before it. The window's own part is the last of a snapshot.
        let mut parts = settled.snapshot.elements().iter();
        let own = parts.rfind(|element| element.depth == 0);
        if let Some(root) = own.filter(|root| !root.name.is_empty()) {
            window.title.clone_from(&root.name);
        }
        let all = Filter::default();
        let now = settled.snapshot.view(&all, &self.limits)?;
        let before = (settled.before.as_ref())
            .map(|before| before.view(&all, &self.limits))
            .transpose()?;
        // One who looked for a text and has it needs no other.
        let early = if early && chars > 0 && (missed || text.is_none()) {
            format!("{EARLY}\n")
        } else {
            String::new()
        };
        let shown = match asked {
            Some(asked) => asked,
            None if chars == 0 => String::new(),
            None => after(&now, before.as_ref().map(|view| (was, view)), chars),
        };
        // The window says some of it below by itself.
        let not_seen = not_seen.lines().filter(|line| !shown.contains(line));
        let missed: String = (missed.then_some("no element holds the text").into_iter())
            .chain(not_seen)
            .map(|line| format!("{line}\n"))
            .collect();
        let aside = aside(&window).map(|said| said + "\n");
        let answer = format!(
            "snapshot {}\nwindow {}\n{}{early}{missed}{shown}",
            settled.number,
            window_form::text(&window, self.limits.snapshot_text_chars),
            aside.unwrap_or_default(),
        );
        bound.session.names(window);
        Ok(Some(answer.trim_end().to_owned()))
    }

    /// Gives a session with no current window the one its last `open` line
    /// brought, on the agent's own desktop and on trial. When there is none
    /// that can be told it has none still: `observe` names them.
    fn take_opened(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        // Only a session on the agent's own desktop notes one.
        if !std::mem::take(&mut self.own.opened) {
            return Ok(());
        }
        let mut choose = |_: &dyn Platform, windows: Vec<_>| only(&windows, SEVERAL);
        let taken = if let Some(bound) = &mut self.bound {
            let taken = bound.session.take_opened(platform, &mut choose);
            bound.on_trial |= taken.is_ok();
            taken
        } else {
            let mut session = self.session()?;
            let taken = session.take_opened(platform, &mut choose);
            if taken.is_ok() {
                self.bound = Some(Bound {
                    session,
                    sparse: false,
                    on_trial: true,
                    new: false,
                });
            } else {
                self.own.opening = Some(session);
            }
            taken
        };
        match taken {
            Err(error) if !matches!(error.code, ErrorCode::StaleRef | ErrorCode::InvalidArgs) => {
                Err(error)
            }
            Err(_) | Ok(()) => Ok(()),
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
/// the window the session has after them: any but those that run with no
/// window too, and a `wait "text"`, which only reads one. The last `open`
/// that a line for a window follows may have brought that one, so the lines
/// before it say nothing.
pub(super) fn used_window(batch: &[Command], result: &BatchResult) -> bool {
    let ran = &batch[..result.done.min(batch.len())];
    let last = ran.iter().rposition(|line| !needs_no_window(line));
    let opens = |line: &Command| matches!(line, Command::Open { .. });
    let from = last.and_then(|last| ran[..last].iter().rposition(opens));
    let windowless =
        |line: &Command| needs_no_window(line) || matches!(line, Command::WaitFor { .. });
    !ran[from.unwrap_or(0)..].iter().all(windowless)
}
