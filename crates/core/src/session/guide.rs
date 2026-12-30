//! What a session shows the person: guide mode, where it points at what they
//! may do and does none of it, and the lines that draw, in every mode.
//!
//! 1. What guide mode refuses. Every line but the drawing ones, `wait` and
//!    `confirm`. `held_to_guide` stands before every other step of a line, so
//!    none of them reaches the safety gate or the platform, and what it lets
//!    through is named here one by one.
//! 2. What is drawn. `circle`, `box`, `arrow`, `highlight` and `note` each add
//!    a shape at an element of the session's window, read again when its line
//!    runs, at a pixel of the picture it last sent, or over the area between
//!    two of them. `say` writes one text in a corner of the person's main
//!    display, in the place of the one before. `clear` takes all of it away.
//! 3. Where. On the person's desktop, and for a shape only where the
//!    session's window shows: over a window that covers it a shape would
//!    point at something else. A window on the agent's own desktop is not on
//!    the person's screen, so there only `say` draws.
//! 4. How long. In guide mode until `clear`, until the person stops the
//!    session, or until offhand ends. In a mode that acts all of it goes
//!    `marks.stay_seconds` after the last line that drew, which the platform
//!    sees to by itself (`Brief`): an agent that goes quiet leaves nothing.
//! 5. How much. `marks.shapes_most` shapes and texts at once, each text one
//!    line of `marks.text_chars` characters after the mark that says whose it
//!    is (`shapes::MARK`). They are counted as the text is shown: a character
//!    that could end the line, reorder it or hide in it is shown as its
//!    escape (`text::visible`), and counts for all of that.
//!
//! A line that draws acts on nothing: it claims no window, reaches neither
//! the safety gate nor the executor, and a dry run draws nothing. The drawing
//! takes no click and is in no picture that offhand takes (`Platform::draw`).

#[cfg(test)]
mod shown_tests;

use std::time::{Duration, Instant};

use super::batch::Session;
use super::{point, shapes};
use crate::actions::{Command, Place, Shape};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::{Brief, Drawing, Platform};
use crate::text::visible;

fn refused(why: String) -> Error {
    Error::new(ErrorCode::Refused, why)
}

/// Whether `command` draws, or takes away what was drawn.
pub(super) const fn draws(command: &Command) -> bool {
    matches!(command, Command::Shape(_) | Command::Clear)
}

/// `refused` for a line that does anything but show, in guide mode.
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
        Mode::Guide | Mode::DryRun | Mode::Background | Mode::Auto | Mode::Drive => Ok(()),
    }
}

impl Session {
    /// Draws what `command` asks for beside what is drawn already. A dry run
    /// checks the text and draws nothing, and any other line is none of this.
    pub(super) fn guides(
        &mut self,
        platform: &mut dyn Platform,
        command: &Command,
    ) -> Result<(), Error> {
        let dry = match self.mode {
            Mode::DryRun => true,
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => false,
        };
        if matches!(command, Command::Clear) && !dry {
            return self.wipes(platform);
        }
        let Command::Shape(shape) = command else {
            return Ok(());
        };
        let most = self.drawn.marks.text_chars as usize;
        // As long as it is shown, so no text is longer for what hides in it.
        let long = |label: &String| visible(label).chars().count() > most;
        if shape.label.as_ref().is_some_and(long) {
            let why = format!(
                "the text of `{}` holds at most {most} characters (marks.text_chars), and one \
                 that is shown as an escape such as \\u{{202e}} counts for each character of that",
                shape.word()
            );
            return Err(Error::new(ErrorCode::InvalidCommand, why));
        }
        if dry {
            return Ok(());
        }
        // Without those whose time is over.
        self.stays();
        let mut drawing = self.shapes.clone();
        match self.place(platform, shape)? {
            Some(at) => {
                let displays = platform.displays().unwrap_or_default();
                let mut on = displays.iter().map(|display| display.bounds);
                let on = on.find(|display| display.holds(at.x, at.y));
                shapes::add(&mut drawing, shape, at, on);
            }
            None => shapes::say(&mut drawing, shape, self.drawn.marks.say_corner),
        }
        let most = self.drawn.marks.shapes_most as usize;
        if drawing.forms.len() + drawing.labels.len() > most {
            return Err(refused(format!(
                "there are {most} shapes and texts already, as many as marks.shapes_most \
                 allows; `clear` takes them away"
            )));
        }
        let timed = match self.mode {
            Mode::Background | Mode::Auto | Mode::Drive => Some(Instant::now()),
            Mode::Guide | Mode::DryRun => None,
        };
        let before = (
            std::mem::replace(&mut self.shapes, drawing),
            self.drawn.since,
        );
        self.drawn.since = timed;
        let shown = self.shows(platform);
        if shown.is_err() {
            (self.shapes, self.drawn.since) = before;
        }
        shown
    }

    /// Takes every shape and text of the agent away.
    pub(super) fn wipes(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        if self.shapes.is_empty() {
            return Ok(());
        }
        (self.shapes, self.drawn.since) = (Drawing::default(), None);
        self.shows(platform)
    }

    /// How long what the agent drew still stays, in a mode that acts. Once
    /// its time is over it is forgotten, as the platform has taken it away.
    fn stays(&mut self) -> Option<Duration> {
        let whole = Duration::from_secs(self.drawn.marks.stay_seconds.into());
        let left = whole.checked_sub(self.drawn.since?.elapsed());
        let left = left.filter(|left| !left.is_zero());
        if left.is_none() {
            (self.shapes, self.drawn.since) = (Drawing::default(), None);
        }
        left
    }

    /// Hands the platform all that is drawn now: what `[marks]` asks for,
    /// and what the agent drew, which goes by itself in a mode that acts.
    pub(super) fn shows(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let stays = self.stays();
        let mut drawing = self.drawn.now.clone();
        let (forms, labels) = (self.shapes.forms.clone(), self.shapes.labels.clone());
        match stays {
            Some(stays) => {
                drawing.brief = Some(Brief {
                    forms,
                    labels,
                    stays,
                });
            }
            None => {
                drawing.forms.extend(forms);
                drawing.labels.extend(labels);
            }
        }
        platform.draw(&drawing)
    }

    /// Where on the person's screen `shape` is drawn. None for one with no
    /// place in a window.
    fn place(&self, platform: &mut dyn Platform, shape: &Shape) -> Result<Option<Bounds>, Error> {
        let pixels = match (shape.at, self.desktop) {
            (Place::Screen, Desktop::Person | Desktop::Own) => return Ok(None),
            (Place::Element(_) | Place::Point(..) | Place::Area(..), Desktop::Own) => {
                return Err(refused(
                    "a shape is drawn on the person's desktop, and the window of this session \
                     is on the agent's own, which they see in the watch window; `say \"...\"` \
                     writes them a text"
                        .to_owned(),
                ));
            }
            (Place::Element(id), Desktop::Person) => return self.shown_at(platform, id).map(Some),
            (Place::Point(x, y), Desktop::Person) => vec![(x, y)],
            (Place::Area(from, to), Desktop::Person) => vec![from, to],
        };
        let picture = self.picture;
        let picture = picture.ok_or_else(|| point::no_picture(self.reshaped))?;
        if let Some((x, y)) = pixels.iter().find(|(x, y)| picture.point(*x, *y).is_none()) {
            let why = format!(
                "the picture has no pixel {x},{y}: it is {} by {} pixels, counted from 0,0 at its \
                 top left",
                picture.width, picture.height
            );
            return Err(Error::new(ErrorCode::InvalidCommand, why));
        }
        let window = self.window.ok_or_else(super::own_desktop::no_window)?;
        // Each where the window is now, and only where it shows.
        let at = point::locate(platform, window, picture, &pixels)?;
        let at: Vec<(i32, i32)> = at.iter().map(|at| (at.x, at.y)).collect();
        Ok(match (at.first(), at.get(1)) {
            (Some(&(x, y)), None) => Some(shapes::spot(x, y)),
            (Some(&from), Some(&to)) => Some(shapes::between(from, to)),
            (None, _) => None,
        })
    }

    /// Where the element `id` is now, if it shows.
    fn shown_at(&self, platform: &mut dyn Platform, id: u32) -> Result<Bounds, Error> {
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
