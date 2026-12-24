//! The windows of the server's session. An `observe` that names one goes to
//! it and keeps those before, as many as `limits.session_windows` allows,
//! and `act` is for the one that was read last. What core's session forgets
//! of a window it leaves is said in its `several`.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Filter;
use offhand_core::platform::{Platform, Window, WindowHandle};
use offhand_core::session::{Before, Session};
use serde_json::Value;

use super::{Bound, Holder};
use crate::args::Pick;
use crate::observe::print;
use crate::window_form;

/// What the read of a window undoes when it fails.
enum Undo {
    /// The window is the one it had: nothing.
    Nothing,
    /// The session has its first window.
    Bind,
    Turn(Before),
}

impl Bound {
    pub(super) fn handle(&self) -> Option<WindowHandle> {
        self.session.current().map(|window| window.handle)
    }

    /// Makes `window` the current one. One that `act` chose, and that no
    /// line ran on, stays the session's when nobody else works it and there
    /// is room.
    fn turn_to(&mut self, window: &Window) -> Result<Before, Error> {
        let session = &mut self.session;
        let full = session.may_have(window.handle).is_err();
        let leaves = self.on_trial && (full || session.kept_off());
        session.turn_to(window, leaves)
    }
}

impl Holder {
    /// Lets go of the windows that closed, for a call that is to list the
    /// windows and `pick` one (see `Session::let_go_of_closed`). `stale_ref`
    /// when it picks one of those, or none after the current one closed, and
    /// when the session may have no other. One it had only on trial is no
    /// loss when it has none besides: the caller did not choose it.
    pub(super) fn let_go_of_closed(
        &mut self,
        platform: &mut dyn Platform,
        pick: &Pick,
    ) -> Result<(), Error> {
        let Some(bound) = &mut self.bound else {
            return Ok(());
        };
        let current = bound.handle();
        let closed = bound.session.let_go_of_closed(platform);
        let has_none = current.is_none_or(|current| closed.contains(&current));
        let only_one = self.limits.session_windows == 1;
        let had_no_other = only_one || bound.session.windows().is_empty();
        if has_none && bound.on_trial && had_no_other {
            self.unbind();
            return Ok(());
        }
        let gone = match pick {
            Pick::Handle(named) if closed.contains(named) => Some(*named),
            _ if has_none && only_one => current,
            Pick::Keyboard if has_none => current,
            Pick::Keyboard | Pick::Handle(_) | Pick::App(_) | Pick::Title(_) => return Ok(()),
        };
        let gone = gone.map_or_else(
            || "the session's window is gone".to_owned(),
            |gone| format!("no window has the handle {}", gone.0),
        );
        let next = if only_one {
            ""
        } else {
            "; name the one to go on in by `app`, `title` or `window`: `status` lists those the \
             session has"
        };
        Err(Error::new(ErrorCode::StaleRef, format!("{gone}{next}")))
    }

    /// The part of `observe` that follows the choice of `window`. When the
    /// read of a window that is not the current one fails, the session has
    /// what it had before. Apart from `observe` so that a test can fail the
    /// read alone.
    pub(in crate::mcp) fn read(
        &mut self,
        platform: &mut dyn Platform,
        window: &Window,
        filter: &Filter,
    ) -> Result<(u64, String, Value), Error> {
        // `status` reads no screen, so the window it names says nothing of
        // the keyboard.
        let listed = Window {
            focused: false,
            ..window.clone()
        };
        let undo = match &mut self.bound {
            None => {
                self.bound = Some(self.bind(&listed)?);
                Undo::Bind
            }
            Some(bound) if bound.handle() == Some(window.handle) => {
                bound.session.names(listed);
                Undo::Nothing
            }
            Some(bound) => Undo::Turn(bound.turn_to(&listed)?),
        };
        let Some(bound) = &mut self.bound else {
            return Err(super::own::no_window());
        };
        let read = bound
            .session
            .observe(platform)
            .and_then(|(number, snapshot)| {
                let sparse = snapshot.says_too_little(self.screenshot.few_elements);
                let (text, data) = print(window, snapshot, filter, &self.limits)?;
                Ok((sparse, (number, text, data)))
            });
        match (read, undo) {
            (Ok((sparse, read)), undo) => {
                bound.sparse = sparse;
                bound.on_trial &= !matches!(undo, Undo::Turn(_));
                Ok(read)
            }
            (Err(error), undo) => {
                match undo {
                    Undo::Nothing => {}
                    Undo::Bind => self.unbind(),
                    Undo::Turn(before) => bound.session.turn_back(before),
                }
                Err(error)
            }
        }
    }

    /// What `status` says of the session's windows, a line each: the current
    /// one, or that there is none, and then the others.
    pub(super) fn windows(&self) -> String {
        let session = self.bound.as_ref().map(|bound| &bound.session);
        let text = |window| window_form::text(window, self.limits.snapshot_text_chars);
        let current = session.and_then(Session::current);
        let mut said = current.map_or_else(|| "none".to_owned(), text);
        let others = session.map(Session::windows).unwrap_or_default();
        for other in others.iter().skip(usize::from(current.is_some())) {
            said.push_str("\nother window ");
            said.push_str(&text(other));
        }
        said
    }
}
