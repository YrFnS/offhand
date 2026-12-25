//! What a batch reports once it has run.

use super::change::Screen;
use crate::error::Error;

/// What became of a batch that was allowed to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchResult {
    /// How many lines ran, counted from the first. In dry-run: how many
    /// passed every check and would run.
    pub done: usize,
    /// The line that stopped the batch. None when every line ran.
    pub stopped: Option<Stop>,
    /// How many lines after the stopping one were dropped unrun.
    pub dropped: usize,
    /// Whether a line passed its checks and went on to act. When that is
    /// the line the batch stopped at, it may have acted before it failed.
    pub began: bool,
    /// Whether the window changed after the lines that ran. Never a
    /// failure: a batch whose lines all ran reports them as done.
    pub screen: Screen,
    /// In auto mode, the way of each line that ran and acted, by its place
    /// in the batch, the first being 1, and of the line the batch stopped at
    /// when that had posted input. Empty in every other mode, which has one
    /// way for all of them.
    pub ways: Vec<(usize, Way)>,
    /// Why the session is now paused, when this batch paused it: at the line
    /// it stopped at, whose error then says the same, or at its last look,
    /// with every line run or one stopped for another reason. A session that
    /// was paused before says it to the lines it refuses.
    pub paused: Option<String>,
    /// What the platform has to say beside that (see `Platform::notes`), as
    /// that the browser it started is on an empty profile.
    pub notes: Box<[String]>,
}

impl BatchResult {
    /// `paused`, unless the line the batch stopped at says it already.
    pub fn pause_untold(&self) -> Option<&str> {
        let told = |why: &&str| {
            let stop = self.stopped.as_ref();
            stop.is_some_and(|stop| stop.error.message.contains(why))
        };
        self.paused.as_deref().filter(|why| !told(why))
    }
}

/// How a line of an auto session acted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// As in background mode, behind the person's windows.
    Behind,
    /// `open` and `window`: on the person's screen, as in drive mode, where
    /// a window may come to the front.
    Screen,
    /// With the person's real mouse or keyboard, as in drive mode.
    Real,
    /// The same, and it stopped after some of its input went out: what that
    /// did only the next snapshot shows.
    Begun,
}

impl Way {
    pub const ALL: [Self; 4] = [Self::Behind, Self::Screen, Self::Real, Self::Begun];

    /// The way as a program is told it.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Behind => "behind",
            Self::Screen => "screen",
            Self::Real => "real_input",
            Self::Begun => "real_input_begun",
        }
    }

    /// The way in the words a result states it in.
    pub const fn said(self) -> &'static str {
        match self {
            Self::Behind => "behind",
            Self::Screen => "on the person's screen",
            Self::Real => "with real input",
            Self::Begun => "begun with real input and cut short",
        }
    }
}

/// The line a batch stopped at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// The line's place in the batch; the first line is 1.
    pub line: usize,
    pub error: Error,
}
