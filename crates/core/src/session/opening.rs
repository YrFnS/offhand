//! A batch that opens an app and works in its window.
//!
//! No caller can number an element of a window nobody has read, so a line
//! after an `open` calls its element by name, or waits for a text, and it
//! looks in the window that `open` brought and in no other: the last `open`
//! before a line decides. `brought` finds that window, which is the
//! session's from then on, in the place of the one it had. When it cannot
//! be told, the first line that needs it stops the batch.
//!
//! So such a batch runs in parts, each in one window, and the result counts
//! the lines of the whole. One with a number or a point after such an
//! `open` fails as a whole before anything is opened: it is of a window
//! that was read before. A batch with no line that looks after an `open`
//! runs in the window the session has, as it always did, and the next one
//! may look there only once its caller was shown that window again.

use super::batch::Session;
use super::brought::{ChooseWindow, Opened};
use super::change::Screen;
use super::hold;
use super::names::numbers;
use super::point;
use super::result::{BatchResult, Stop};
use crate::actions::Command;
use crate::error::{Error, ErrorCode};
use crate::platform::{Platform, Window};

/// Whether a session with no window runs `command`.
pub const fn needs_no_window(command: &Command) -> bool {
    match command {
        Command::Open { .. }
        | Command::Close { .. }
        | Command::Clipboard { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::Confirm { .. } => true,
        Command::Click { .. }
        | Command::Upload { .. }
        | Command::Move { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Key { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::WaitFor { .. }
        | Command::Named(_) => false,
    }
}

/// Whether `command` finds what it is after when it runs: it calls its
/// element by name or waits for a text.
pub const fn looks(command: &Command) -> bool {
    matches!(command, Command::Named(_) | Command::WaitFor { .. })
}

/// Whether `command` names an element or a point of a window that was read
/// before.
fn shown(command: &Command) -> bool {
    !numbers(command).is_empty() || point::names_one(command)
}

const fn is_open(command: &Command) -> bool {
    matches!(command, Command::Open { .. })
}

/// Whether `batch` finds all it acts on when it runs: a line looks, and
/// none is of a window that was read before.
pub fn by_name(batch: &[Command]) -> bool {
    batch.iter().any(looks) && !batch.iter().any(shown)
}

/// The place in `batch` of the next `open` whose window a line needs before
/// another `open` comes.
fn next_opening(batch: &[Command]) -> Option<usize> {
    let next = |line: &&Command| is_open(line) || !needs_no_window(line);
    let brings = |at: &usize| {
        let after = batch[at + 1..].iter().find(next);
        is_open(&batch[*at]) && after.is_some_and(|line| !is_open(line))
    };
    (0..batch.len()).find(brings)
}

impl Session {
    /// `run`, for a batch that may open an app and work in its window, and
    /// for a session that may have no window yet: a caller that takes lines
    /// from outside calls this one. `choose` says which of the windows an
    /// `open` brought the session may have; it is asked again while an app
    /// is slow to show one.
    pub fn run_opening(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        batch: &[Command],
        choose: &mut ChooseWindow<'_>,
    ) -> Result<BatchResult, Error> {
        // `run` plans each part again, which holds nothing where it begins.
        hold::plan(batch)?;
        self.lending(platform, batch, |session, platform| {
            session.run_parts(platform, snapshot, batch, choose)
        })
    }

    fn run_parts(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        batch: &[Command],
        choose: &mut ChooseWindow<'_>,
    ) -> Result<BatchResult, Error> {
        self.was_read()?;
        let first = batch.iter().take_while(|line| !is_open(line));
        if self.bound() && self.opening.unseen && first.into_iter().any(looks) {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "an `open` line ran since you were last shown a window, so nothing says in which \
                 one a name or a text is to be looked for, and nothing was done; observe again, \
                 or put the `open` line before this one in the same batch",
            ));
        }
        let opens = batch.iter().position(is_open);
        let named = opens.is_some_and(|at| batch[at..].iter().any(looks));
        let unread = !self.bound() && by_name(batch);
        // With no window and a number `run` fails the batch as a whole.
        if !named && !unread || !self.bound() && batch.iter().any(shown) {
            return self.run_part(platform, snapshot, batch, None);
        }
        let next = |rest| if named { next_opening(rest) } else { None };
        if let Some(open) = next(batch)
            && let Some(line) = batch[open..].iter().position(shown)
        {
            return Err(Error::new(
                ErrorCode::StaleRef,
                format!(
                    "line {} gives a number or a point after an `open` line whose window other \
                     lines look in, and it is of the window before that, so nothing was done; \
                     call the element by its name",
                    open + line + 1
                ),
            ));
        }
        let mut all = BatchResult {
            done: 0,
            stopped: None,
            dropped: batch.len(),
            began: false,
            screen: Screen::NotLooked,
            ways: Vec::new(),
            paused: None,
            notes: Box::default(),
            clips: Box::default(),
        };
        let (mut number, mut brought) = (snapshot, false);
        loop {
            let rest = &batch[all.done..];
            self.lent.before = all.done;
            let open = next(rest);
            let free = rest.iter().take_while(|line| needs_no_window(line)).count();
            let lines = match open {
                Some(0) => free,
                Some(at) if !self.bound() => free.min(at),
                Some(at) => at,
                None if !self.bound() => free,
                None => rest.len(),
            };
            let before = (open == Some(0)).then(|| self.before_open(platform));
            let ran = (before.transpose())
                .and_then(|before| self.run_part(platform, number, &rest[..lines], before));
            let part = match ran {
                Ok(part) => part,
                // Nothing ran yet, so the batch fails as a whole.
                Err(error) if all.done == 0 && !brought => return Err(error),
                Err(error) => return Ok(stopped(all, error)),
            };
            let ways = part.ways.iter().map(|(line, way)| (all.done + line, *way));
            all.ways.extend(ways);
            all.done += part.done;
            all.dropped -= part.done;
            all.began |= part.began;
            all.paused = part.paused.or(all.paused);
            all.notes = [all.notes, part.notes].concat().into();
            // Nothing in the window had to be done, but it is new.
            all.screen = if brought && part.screen == Screen::Already {
                Screen::NotLooked
            } else {
                part.screen
            };
            if let Some(stop) = part.stopped {
                if !brought || !self.taken_over(platform, choose) {
                    return Ok(stopped(all, stop.error));
                }
            } else if all.done == batch.len() {
                return Ok(all);
            } else if open == Some(0) || !self.bound() && open != Some(lines) {
                if let Err(error) = self.take_opened(platform, choose) {
                    return Ok(stopped(all, error));
                }
                brought = true;
            }
            number = self.number;
        }
    }

    /// `run` for a part of a batch, which notes what its last `open` named.
    /// `before` is given for one whose window lines look in, and holds the
    /// windows there were before it.
    fn run_part(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        part: &[Command],
        before: Option<Vec<Window>>,
    ) -> Result<BatchResult, Error> {
        self.opening.gone = None;
        let ran = self.run(platform, snapshot, part);
        self.opening.until = None;
        let ran = ran?;
        let tried = &part[..part.len().min(ran.done + 1)];
        if let Some(at) = tried.iter().rposition(is_open)
            && let Command::Open { what } = &tried[at]
        {
            // One that failed leaves nobody knowing what is there now.
            self.opening.opened = (at < ran.done).then(|| Opened::new(what, before));
            self.opening.unseen = true;
        }
        Ok(ran)
    }
}

/// `all`, stopped with `error` at the line after the ones that ran.
fn stopped(all: BatchResult, error: Error) -> BatchResult {
    BatchResult {
        stopped: Some(Stop {
            line: all.done + 1,
            error,
        }),
        dropped: all.dropped - 1,
        ..all
    }
}
