//! Running the lines of a reply while the model still writes it
//! (`run.lines_as_they_arrive`).
//!
//! A line counts once its line break came, and the last one, which may have
//! none, once the model says that its reply is whole. So a reply that is cut
//! off runs none of the line it was cut in: `click #1` can be the start of
//! `click #12`.
//!
//! The format is that of `reply`, read a line at a time. What is not known
//! before the end is not guessed:
//!
//! - Lines run as they come in the one fenced block of a reply, and in a reply
//!   that begins with a command line. After talk with no fence nobody knows
//!   yet which lines are meant, so such a reply is read whole, as is one that
//!   begins with `done` or `fail`.
//! - From an `open`, `hold` or `clipboard` line on the lines run together at the
//!   end: the ones after it look in the window it brings, go with what it holds
//!   down, or use what it lends (see `Session::run_opening`).
//! - A reply that breaks the format before a line ran is read whole too, so it
//!   runs nothing and is asked for again. One that breaks it later has run the
//!   lines before that place, stops there as at a line that failed, and the
//!   model is told so.
//!
//! What a reply asks for passes every check it passes when it is read whole.
//! Only a session that posts no real input takes a reply this way (see
//! `Session::takes_pieces`).

use std::time::Duration;

use super::model::ModelError;
use super::reply::{self, BLOCKS, Line, NOT_ALONE, UNCLOSED, is_fence, too_many};
use crate::actions::Command;
use crate::error::{Error, ErrorCode};
use crate::platform::{Platform, Window};
use crate::session::{Arrived, BatchResult, ChooseWindow, Session};

/// `window`, which also notes in `app` whose window an `open` line brought.
pub(super) fn noting<'a>(
    window: &'a mut ChooseWindow<'_>,
    app: &'a mut Option<String>,
) -> impl FnMut(&dyn Platform, Vec<Window>) -> Result<Window, Error> + 'a {
    |platform, windows| {
        let given = window(platform, windows)?;
        *app = Some(given.app.clone());
        Ok(given)
    }
}

/// Where in a reply its next line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Nothing but blank lines came.
    Start,
    /// Talk came, and no fence yet.
    Talk,
    /// In a reply that began with a command line.
    Bare,
    /// In its fenced block.
    Inside,
    /// After that block: talk.
    After,
    /// The reply is to be read whole.
    Whole,
}

/// Whether what `line` brings, holds down or lends lasts to the batch's end.
fn lasts(line: &Command) -> bool {
    match line {
        Command::Named(named) => lasts(named.line()),
        Command::Open { .. } | Command::Hold { .. } | Command::Clipboard { .. } => true,
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Key { .. }
        | Command::Release { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Close { .. }
        | Command::Upload { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => false,
    }
}

/// A reply that is still being written.
pub(super) struct Arriving<'a, 'w> {
    /// The number of the snapshot its numbers are of.
    number: u64,
    /// The most lines it may hold.
    most: usize,
    window: &'a mut ChooseWindow<'w>,
    app: &'a mut Option<String>,
    place: Place,
    /// All that came, and how much of it was read.
    said: String,
    read: usize,
    lines: Vec<Command>,
    notes: Vec<String>,
    /// How many of `lines` were handed to the session: the rest wait for the
    /// end of the reply.
    sent: usize,
    all: Arrived,
    /// How long the lines took so far.
    took: Duration,
}

/// What a reply came to that ran lines as it was written.
pub(super) struct Ran {
    /// What came of it.
    pub said: String,
    pub lines: Vec<Command>,
    pub notes: Vec<String>,
    pub result: BatchResult,
    pub took: Duration,
    /// Why the rest of it did not come.
    pub broke: Option<ModelError>,
}

impl<'a, 'w> Arriving<'a, 'w> {
    pub fn new(
        number: u64,
        most: usize,
        window: &'a mut ChooseWindow<'w>,
        app: &'a mut Option<String>,
    ) -> Self {
        Self {
            number,
            most,
            window,
            app,
            place: Place::Start,
            said: String::new(),
            read: 0,
            lines: Vec::new(),
            notes: Vec::new(),
            sent: 0,
            all: Arrived::default(),
            took: Duration::ZERO,
        }
    }

    /// Whether a line of the reply was handed to the session, so that the
    /// reply cannot be asked for again as if nothing had come of it.
    pub const fn began(&self) -> bool {
        self.sent > 0
    }

    /// Whether nothing that is still to come of the reply can run.
    pub const fn over(&self) -> bool {
        self.all.stopped()
    }

    /// Forgets a reply that broke off before a line of it ran.
    pub fn again(&mut self) {
        self.place = Place::Start;
        (self.said, self.read) = (String::new(), 0);
        (self.lines, self.notes) = (Vec::new(), Vec::new());
    }

    /// Takes in `text`, the next part of the reply, and runs what lines are
    /// whole with it.
    pub fn take(&mut self, text: &str, session: &mut Session, platform: &mut dyn Platform) {
        self.said.push_str(text);
        while let Some(end) = self.said[self.read..].find('\n') {
            let line = self.said[self.read..self.read + end].to_owned();
            self.read += end + 1;
            self.line(line.trim_end_matches('\r'), session, platform);
        }
    }

    /// Takes in one whole line.
    fn line(&mut self, text: &str, session: &mut Session, platform: &mut dyn Platform) {
        if text.trim().is_empty() || self.over() {
            return;
        }
        let fence = is_fence(text);
        let place = match (self.place, &fence) {
            (Place::Whole, _) | (Place::After, Ok(false)) => return,
            (Place::After, Ok(true) | Err(_)) => {
                self.breaks(BLOCKS.to_owned(), session, platform);
                return;
            }
            (Place::Start | Place::Talk, Ok(true)) => {
                self.place = Place::Inside;
                return;
            }
            (Place::Inside, Ok(true)) => {
                self.place = Place::After;
                return;
            }
            (place, _) => place,
        };
        let read = match fence {
            Ok(false) => reply::line(text),
            // A fence after a command line that stood before it.
            Ok(true) => Err(reply::MARK_INSIDE.to_owned()),
            Err(why) => Err(why),
        };
        let fails = match (place, read) {
            (Place::Start, Ok(Line::End(_))) | (Place::Talk, Ok(_)) => {
                self.place = Place::Whole;
                return;
            }
            (Place::Start | Place::Talk, Err(_)) => {
                self.place = Place::Talk;
                return;
            }
            (_, Ok(Line::Command(_) | Line::Note(_)))
                if self.lines.len() + self.notes.len() == self.most =>
            {
                Some(too_many(self.most))
            }
            (_, Ok(Line::Command(command))) => {
                self.lines.push(command);
                None
            }
            (_, Ok(Line::Note(words))) => {
                self.notes.push(words);
                None
            }
            (_, Ok(Line::End(_))) => Some(NOT_ALONE.to_owned()),
            (_, Err(why)) => Some(why),
        };
        if place == Place::Start {
            self.place = Place::Bare;
        }
        match fails {
            Some(why) => self.breaks(why, session, platform),
            None => self.run(session, platform),
        }
    }

    /// The reply broke the format, for the reason `why`. The lines before that
    /// place count, those that waited too.
    fn breaks(&mut self, why: String, session: &mut Session, platform: &mut dyn Platform) {
        if self.began() {
            self.send(session, platform);
            self.all.stop(Error::new(ErrorCode::InvalidCommand, why));
        } else {
            self.place = Place::Whole;
        }
    }

    /// Hands the session the lines that need not wait for the others.
    fn run(&mut self, session: &mut Session, platform: &mut dyn Platform) {
        if !self.lines[self.sent..].iter().any(lasts) {
            self.send(session, platform);
        }
    }

    fn send(&mut self, session: &mut Session, platform: &mut dyn Platform) {
        let lines = &self.lines[self.sent..];
        if lines.is_empty() {
            return;
        }
        let begun = session.now();
        let brought = &mut noting(self.window, self.app);
        session.run_piece(platform, self.number, &mut self.all, lines, brought);
        self.sent = self.lines.len();
        self.took += session.now().saturating_sub(begun);
    }

    /// The reply is over: `reply` is the whole of it, or why there is no more.
    /// It is given back when no line of it ran, to be read whole.
    pub fn ends(
        mut self,
        reply: Result<String, ModelError>,
        session: &mut Session,
        platform: &mut dyn Platform,
    ) -> Result<Ran, Result<String, ModelError>> {
        if !self.began() {
            return Err(reply);
        }
        let broke = match reply {
            Ok(_) => {
                let last = self.said[self.read..].to_owned();
                self.line(&last, session, platform);
                if self.place == Place::Inside {
                    self.breaks(UNCLOSED.to_owned(), session, platform);
                }
                self.send(session, platform);
                None
            }
            // It was given up because a line had stopped it.
            Err(_) if self.over() => None,
            Err(why) => {
                let (ModelError::Transient(said) | ModelError::Final(said)) = &why;
                let said = format!("your reply broke off here, and no more of it ran: {said}");
                self.all.stop(Error::new(ErrorCode::Io, said));
                let waited = self.lines.len() - self.sent;
                self.all.drop_lines(waited.saturating_sub(1));
                Some(why)
            }
        };
        let begun = session.now();
        let result = session.no_more_pieces(platform, self.all);
        Ok(Ran {
            said: self.said,
            lines: self.lines,
            notes: self.notes,
            result,
            took: self.took + session.now().saturating_sub(begun),
            broke,
        })
    }
}
