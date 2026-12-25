//! The windows of one session. It reads and acts on one at a time, its
//! current window. With `with_windows` it has more, to go back to.
//!
//! All it keeps of one that is not the current one is its handle and its
//! names. What was read of a window and done in it ends when the session
//! turns to another: its snapshot and its picture, the field that `focus`
//! named, the pieces of a text, what an `open` line brought. So a window it
//! goes back to is read anew, and no line reaches it before that. What
//! counts for the session goes on: its mode, the stop, the pause, the lines
//! it has taken up, what the person said of real input, and the numbers of
//! its snapshots, of which none comes twice.

use super::batch::Session;
use super::brought::Opening;
use crate::error::{Error, ErrorCode};
use crate::platform::{Platform, Window, WindowHandle};
use crate::text::quote;

/// The windows a session has, in the order they came.
#[derive(Debug)]
pub(super) struct Windows {
    all: Vec<Window>,
    /// How many it may have at a time.
    pub(super) most: usize,
    /// Whether the session came to its current window and the current
    /// number is from before that: it is of no snapshot of this window.
    pub(super) unread: bool,
}

impl Default for Windows {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            most: 1,
            unread: false,
        }
    }
}

/// What a session had before it turned to another window.
#[derive(Debug)]
pub struct Before {
    all: Vec<Window>,
    window: Option<WindowHandle>,
    opening: Opening,
    number: u64,
}

fn is_closed(platform: &mut dyn Platform, window: WindowHandle) -> bool {
    // No app is asked, so one that hangs holds nothing up.
    let read = platform.window(window, None);
    read.is_err_and(|error| error.code == ErrorCode::StaleRef)
}

impl Session {
    /// Lets it have `limits.session_windows` windows at a time. By default
    /// it has one, and an `open` line that brings another takes it to that.
    #[must_use]
    pub const fn with_windows(mut self) -> Self {
        self.windows.most = self.limits.session_windows;
        self
    }

    /// Its windows by their latest names, the current one first.
    pub fn windows(&self) -> Vec<&Window> {
        let is_current = |window: &&Window| Some(window.handle) == self.window;
        let (mut windows, others): (Vec<_>, Vec<_>) = self.windows.all.iter().partition(is_current);
        windows.extend(others);
        windows
    }

    /// The window it reads and acts on. None before it has one, and once
    /// that one closed.
    pub fn current(&self) -> Option<&Window> {
        let mut all = self.windows.all.iter();
        all.find(|window| Some(window.handle) == self.window)
    }

    /// The number of its latest snapshot; 0 before the first.
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// Takes `window`, one of its own or a new one, by the names it has now.
    pub fn names(&mut self, window: Window) {
        let mut all = self.windows.all.iter_mut();
        match all.find(|old| old.handle == window.handle) {
            Some(old) => *old = window,
            None => self.windows.all.push(window),
        }
    }

    /// `refused` when `window` would be one more than it may have.
    pub fn may_have(&self, window: WindowHandle) -> Result<(), Error> {
        let Windows { all, most, .. } = &self.windows;
        if all.len() < *most || all.iter().any(|has| has.handle == window) {
            return Ok(());
        }
        let said = if let ([only], 1) = (&**all, most) {
            format!(
                "this session is bound to the window {}; limits.session_windows is 1, so another \
                 window needs another offhand mcp server",
                self.named(only)
            )
        } else {
            let has: Vec<_> = all.iter().map(|has| has.handle.0.to_string()).collect();
            format!(
                "the session has as many windows as limits.session_windows allows ({most}): {}; \
                 no other is added until one of them closes",
                has.join(", ")
            )
        };
        Err(Error::new(ErrorCode::Refused, said))
    }

    /// Makes `window` the current one, for the caller to observe next, and
    /// gives what `turn_back` takes when that fails. With `leaves` it lets
    /// go of the one it had. `refused`, with nothing changed, when it may
    /// not have it (`may_have`).
    pub fn turn_to(&mut self, window: &Window, leaves: bool) -> Result<Before, Error> {
        if !leaves {
            self.may_have(window.handle)?;
        }
        let before = Before {
            all: self.windows.all.clone(),
            window: self.window,
            opening: std::mem::take(&mut self.opening),
            number: self.number,
        };
        if leaves {
            self.unbind();
        }
        self.forget();
        // Both were said of the window it had.
        (self.stirred, self.kept_off) = (false, false);
        self.bind_to(window)?;
        Ok(before)
    }

    /// Goes back to what it had before `turn_to`. A caller may have sent
    /// lines ahead for the number that window would have had and for those
    /// after it, so none is good now: whatever is meant, it has to observe.
    pub fn turn_back(&mut self, before: Before) {
        self.forget();
        let side = &self.stop_key.side;
        self.number = side.next(side.next(before.number));
        (self.windows.all, self.window) = (before.all, before.window);
        self.opening = before.opening;
        self.windows.unread = true;
        self.tells();
    }

    /// Lets go of its windows that closed, and names them. It is asked
    /// before the windows are listed: a list is a new truth for every handle
    /// in it, so a new window with the handle of one that closed would pass
    /// for that one from then on. A session that may have one window keeps
    /// it all the same, and is over with it.
    pub fn let_go_of_closed(&mut self, platform: &mut dyn Platform) -> Vec<WindowHandle> {
        let handles = self.windows.all.iter().map(|window| window.handle);
        let mut closed: Vec<_> = handles.chain(self.window).collect();
        closed.dedup();
        closed.retain(|window| is_closed(platform, *window));
        self.asking.over(&closed);
        if self.windows.most == 1 || closed.is_empty() {
            return closed;
        }
        if self.window.is_some_and(|window| closed.contains(&window)) {
            self.forget();
            // A line for this one is not to look in what `open` brought.
            self.opening = Opening::default();
        }
        let stays = |window: &Window| !closed.contains(&window.handle);
        self.windows.all.retain(stays);
        self.tells();
        closed
    }

    /// Takes the current window back, and all that was read of it: for a
    /// caller whose first read of it failed, so that the session can be
    /// given another. What the session has counted and seen of the person
    /// stays.
    pub fn unbind(&mut self) {
        let window = self.window;
        // Nothing says later that a window it does not have has closed.
        self.asking.over(window.as_slice());
        self.windows.all.retain(|had| Some(had.handle) != window);
        self.forget();
    }

    /// Ends what the session knows of its current window, and has none.
    pub(super) fn forget(&mut self) {
        (self.window, self.snapshot, self.picture) = (None, None, None);
        (self.later, self.typing) = (None, None);
        (self.reshaped, self.unmoved, self.glanced) = (false, false, None);
        self.pieces = super::piece::Pieces::default();
    }

    /// Tells the list of agents which windows it has.
    pub(super) fn tells(&self) {
        if let Some(seat) = &self.stop_key.seat {
            seat.windows(&self.windows());
        }
    }

    /// `stale_ref` for a batch while no number is of the current window.
    pub(super) fn was_read(&self) -> Result<(), Error> {
        if !self.windows.unread {
            return Ok(());
        }
        let of = self.current().map(|window| self.named(window));
        let of = of.map_or_else(String::new, |of| format!(", {of},"));
        Err(Error::new(
            ErrorCode::StaleRef,
            format!(
                "the current window{of} was not read since the session came to it, so no \
                 snapshot is of it, and nothing was done; observe the window that is meant"
            ),
        ))
    }

    /// `window` as an error names it.
    fn named(&self, window: &Window) -> String {
        let quoted = |text: &str| quote(text, self.limits.snapshot_text_chars);
        let (app, title) = (quoted(&window.app), quoted(&window.title));
        format!("{} {app} {title}", window.handle.0)
    }

    /// What a batch for snapshot number `snapshot` is answered, which is not
    /// the current one. Of several windows the caller is told which that is
    /// of: the old number may be another's.
    pub(super) fn not_current(&self, snapshot: u64) -> Error {
        let of = match self.current() {
            Some(current) if self.windows.most > 1 => format!(
                ", which is of the window {}; observe the window that is meant",
                self.named(current)
            ),
            Some(_) | None => "; observe again".to_owned(),
        };
        let now = self.number;
        Error::new(
            ErrorCode::StaleRef,
            format!("snapshot {snapshot} is not the current one ({now}){of}"),
        )
    }
}
