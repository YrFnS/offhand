//! The clipboard, as core sees it.

use crate::error::Error;

/// What the clipboard holds right now, without what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// Another number once somebody put something else there, or the same
    /// thing once more. A platform that cannot tell the latter says so by the
    /// same number.
    pub stamp: u64,
    pub text: bool,
    /// Its app marked it as nothing for other programs to read, as a password
    /// manager does.
    pub secret: bool,
}

/// The clipboard of the person's desktop, which the agent's own shares. It
/// is the person's: core changes it only while it has what was there kept,
/// and has that given back at the end of the same batch.
///
/// A platform gives back what it keeps when it is dropped, too. No call shows
/// anything or posts input, and none waits longer for the app that has the
/// clipboard than one request to an app may take.
pub trait Clipboard {
    fn held(&mut self) -> Result<Held, Error>;

    /// The first `most` characters of the text it holds. `refused` when it
    /// holds none, and when it is `secret`.
    fn text(&mut self, most: usize) -> Result<String, Error>;

    /// Takes what it holds aside, in every form it has. `refused`, with
    /// nothing changed, when that could not be put back whole.
    fn keep(&mut self) -> Result<(), Error>;

    /// Puts `text` there in place of what it holds, or nothing at all for an
    /// empty one. The system's history of the clipboard is told to leave it
    /// out, where the system has one.
    fn put(&mut self, text: &str) -> Result<(), Error>;

    /// Puts back what `keep` took aside, and forgets it. With `leave` it only
    /// forgets it: the person has put something else there since.
    fn give_back(&mut self, leave: bool) -> Result<(), Error>;
}
