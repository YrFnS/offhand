//! A batch whose lines come one after another, while the caller still waits
//! for the rest of them: offhand's own loop runs a reply as it is written
//! (see `brain::arriving`).
//!
//! Each piece is a batch of its own to everything that judges it, and passes
//! what every batch passes. Two things are of the whole, as with a batch that
//! came at once: the first line that fails or is refused drops all that come
//! after it, and the look for a change is taken once, after the last line.
//!
//! It is for a session that posts no real input. The person's own mouse and
//! keyboard are watched while a batch acts and not between two, and the wait
//! for the next line is such a gap.

use super::batch::Session;
use super::brought::ChooseWindow;
use super::change::{self, Screen};
use super::result::{BatchResult, Clips, Stop};
use crate::actions::Command;
use crate::error::Error;
use crate::modes::Mode;
use crate::platform::Platform;

/// What became of the lines of such a batch so far.
#[derive(Debug, Default)]
pub struct Arrived {
    done: usize,
    dropped: usize,
    stopped: Option<Stop>,
    began: bool,
    /// Whether a line that ran may have changed the window.
    acted: bool,
    /// The screen after the last piece.
    screen: Option<Screen>,
    paused: Option<String>,
    notes: Vec<String>,
    /// What `clipboard get` lines read, by their place in the whole.
    clips: Clips,
}

impl Arrived {
    /// Whether a line stopped the batch, so that none after it runs.
    pub const fn stopped(&self) -> bool {
        self.stopped.is_some()
    }

    /// Stops the batch at the line after the last one that ran, with `error`:
    /// what came there is no line. It changes nothing once a line stopped it.
    pub fn stop(&mut self, error: Error) {
        let line = self.done + 1;
        self.stopped.get_or_insert(Stop { line, error });
    }

    /// Counts `lines` that will not run, though they came.
    pub const fn drop_lines(&mut self, lines: usize) {
        self.dropped += lines;
    }

    fn add(&mut self, lines: &[Command], ran: Result<BatchResult, Error>) {
        let ran = match ran {
            Ok(ran) => ran,
            Err(error) => {
                self.stop(error);
                self.dropped += lines.len().saturating_sub(1);
                return;
            }
        };
        if let Some(stop) = ran.stopped {
            self.stop(stop.error);
        }
        let before = std::mem::take(&mut self.clips);
        self.clips = before.then(self.done, *ran.clips);
        self.done += ran.done;
        self.dropped += ran.dropped;
        self.began |= ran.began;
        let already = ran.screen == Screen::Already;
        self.acted |= !already && lines[..ran.done].iter().any(change::acts);
        self.screen = Some(ran.screen);
        self.paused = ran.paused.or(self.paused.take());
        self.notes.extend(ran.notes);
    }
}

impl Session {
    /// Whether this session runs a batch in pieces (see the module).
    pub const fn takes_pieces(&self) -> bool {
        matches!(self.mode, Mode::DryRun | Mode::Background)
    }

    /// Runs `lines`, the next of the batch `all`, as `run_opening` does, and
    /// looks for no change: more of the batch may come. A line that looks in
    /// the window an `open` brings is of one piece with that `open`.
    pub fn run_piece(
        &mut self,
        platform: &mut dyn Platform,
        snapshot: u64,
        all: &mut Arrived,
        lines: &[Command],
        choose: &mut ChooseWindow<'_>,
    ) {
        if all.stopped() {
            all.dropped += lines.len();
            return;
        }
        self.more_to_come = true;
        let ran = self.run_opening(platform, snapshot, lines, choose);
        self.more_to_come = false;
        all.add(lines, ran);
    }

    /// The result of the batch `all`, whose last piece ran: the look for a
    /// change follows here, when a line acted.
    pub fn no_more_pieces(&mut self, platform: &mut dyn Platform, all: Arrived) -> BatchResult {
        let last = all.screen.unwrap_or(Screen::NotLooked);
        let screen = match last {
            Screen::NotLooked | Screen::Already if all.acted => {
                self.screen_after(platform, true, false)
            }
            last @ (Screen::NotLooked
            | Screen::Already
            | Screen::Changed { .. }
            | Screen::Unchanged { .. }
            | Screen::Unknown { .. }) => last,
        };
        // Which elements that look left out nobody noted, so the next read of
        // the window is a whole one.
        self.unmoved = false;
        BatchResult {
            done: all.done,
            stopped: all.stopped,
            dropped: all.dropped,
            began: all.began,
            screen,
            // Of an auto session alone, which takes no pieces.
            ways: Vec::new(),
            paused: all.paused,
            notes: all.notes.into(),
            clips: Box::new(all.clips),
        }
    }
}
