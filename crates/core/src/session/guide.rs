//! Guide mode: the session points at what the person may do, and does none of
//! it.
//!
//! 1. What is refused. Every line but the drawing ones, `wait` and `confirm`.
//!    `held_to_guide` stands before every other step of a line, so none of them
//!    reaches the safety gate or the platform, and what it lets through is
//!    named here one by one.
//! 2. What is drawn. `circle`, `box`, `arrow`, `highlight` and `note` each add a
//!    shape at an element of the session's window, read again when its line
//!    runs, and `clear` takes all of them away. They stay until then, until
//!    the person stops the session, or until offhand ends.
//! 3. Where. Only at an element that shows: over a window that covers it a shape
//!    would point at something else.
//!
//! The drawing takes no click and is in no picture that offhand takes
//! (`Platform::draw`). Its lines run in no other mode but a dry run, which
//! draws nothing: elsewhere a shape would lie over what the agent works on,
//! and say nothing of it.

use super::batch::Session;
use crate::actions::{Command, Shape};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::{Drawing, Platform};

/// The most shapes there are at once.
const MOST: usize = 50;

fn refused(why: String) -> Error {
    Error::new(ErrorCode::Refused, why)
}

/// Whether `command` draws, or takes away what was drawn.
pub(super) const fn draws(command: &Command) -> bool {
    matches!(command, Command::Shape(_) | Command::Clear)
}

/// `refused` for a line that is not of `mode`: one that does anything but show
/// in guide mode, and one that draws in a mode that acts.
pub(super) fn held_to_guide(mode: Mode, command: &Command) -> Result<(), Error> {
    let shows = match command {
        Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => true,
        // Told by the line it is.
        Command::Named(named) => return held_to_guide(mode, named.line()),
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Key { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Upload { .. }
        | Command::Close { .. }
        | Command::Clipboard { .. } => false,
    };
    match mode {
        Mode::Guide if !shows => Err(refused(
            "guide mode does nothing for the person: show them where with `circle #5 \"Press \
             this\"`, and let them do it"
                .to_owned(),
        )),
        Mode::Background | Mode::Auto | Mode::Drive if draws(command) => Err(refused(
            "shapes are drawn in guide mode only, where no line acts: `--mode guide`".to_owned(),
        )),
        Mode::Guide | Mode::DryRun | Mode::Background | Mode::Auto | Mode::Drive => Ok(()),
    }
}

impl Session {
    /// Draws what `command` asks for beside what is drawn already, and nothing
    /// in a dry run or for any other line.
    pub(super) fn guides(
        &mut self,
        platform: &mut dyn Platform,
        command: &Command,
    ) -> Result<(), Error> {
        if self.mode != Mode::Guide {
            return Ok(());
        }
        if matches!(command, Command::Clear) {
            return self.wipes(platform);
        }
        let Command::Shape(shape) = command else {
            return Ok(());
        };
        if self.shapes.forms.len() + self.shapes.labels.len() >= MOST {
            return Err(refused(format!(
                "there are {MOST} shapes already; `clear` takes them away"
            )));
        }
        let at = self.shown_at(platform, shape)?;
        let mut drawing = self.shapes.clone();
        let displays = platform.displays().unwrap_or_default();
        let mut on = displays.iter().map(|display| display.bounds);
        let on = on.find(|display| display.holds(at.x, at.y));
        super::shapes::add(&mut drawing, shape, at, on);
        platform.draw(&drawing)?;
        self.shapes = drawing;
        Ok(())
    }

    /// Takes every shape away.
    pub(super) fn wipes(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        if self.shapes.is_empty() {
            return Ok(());
        }
        self.shapes = Drawing::default();
        platform.draw(&self.shapes)
    }

    /// Where the element of `shape` is now, if it shows.
    fn shown_at(&self, platform: &mut dyn Platform, shape: &Shape) -> Result<Bounds, Error> {
        let id = shape.element;
        let missing = || {
            Error::new(
                ErrorCode::InvalidCommand,
                format!("no element of the current snapshot has the number {id}; observe again"),
            )
        };
        let snapshot = self.live().ok_or_else(missing)?;
        let element = snapshot.element(id).ok_or_else(missing)?;
        let handle = snapshot.handle(id).ok_or_else(missing)?;
        let now = platform.element(handle)?;
        if now.role != element.role || now.name != element.name {
            return Err(Error::new(
                ErrorCode::StaleRef,
                format!("#{id} is another element now; observe again"),
            ));
        }
        let at = now.bounds.filter(|at| at.width > 0 && at.height > 0);
        let at = at.ok_or_else(|| {
            refused(format!(
                "#{id} is not on the screen now, as when it is scrolled out of sight; ask the \
                 person to bring it there"
            ))
        })?;
        let window = snapshot.owned(id).map(|(owned, _)| owned).or(self.window);
        let window = window.ok_or_else(super::own_desktop::no_window)?;
        let x = at.x.saturating_add_unsigned(at.width / 2);
        let y = at.y.saturating_add_unsigned(at.height / 2);
        if !platform.shows_at(window, x, y)? {
            return Err(refused(format!(
                "another window covers #{id}, so a shape there would point at that one; ask the \
                 person to bring the window to the front"
            )));
        }
        Ok(at)
    }
}
