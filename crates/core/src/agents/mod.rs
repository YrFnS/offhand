//! Several agents on one computer: the list they share.
//!
//! Each agent is an offhand process of its own, and nothing runs beside
//! them to keep a list. So the list is a folder, and what makes an entry
//! true is a lock the system lets go of when its process ends, however it
//! ends. For agent 2 the folder holds:
//!
//! - `2.lock`, which its process holds locked for as long as it lives;
//! - `2.<token>.agent`, empty: its name is all that a stop has to know of
//!   the agent. The token is a random number of that one session;
//! - `2.json`, what it says of itself (see `Entry`), written whole and
//!   swapped in by a rename, so that nobody reads half of one;
//! - `2.<token>.stop`, once somebody asked it to stop (see `stop`). A later
//!   agent 2 has another token, and is not stopped by it;
//!
//! and for the window with the handle 103, which an agent works,
//! `window-103.lock` and `window-103.json` (see `claim`), with the number
//! of the display before that of the window where each display has its own.
//! A session whose caller gave it a name has two files more, which stay after
//! it ended (see `named`).
//!
//! `stop-key.json` says when an agent last pressed the stop key, while others
//! were there (see `turns`), and `clipboard.lock` is locked by the one that has
//! the person's clipboard lent (see `clipboard`).
//!
//! A server on both desktops is one agent with a session on each: one
//! number, one stop, and windows of their own for each of the two (see
//! `Seat::beside`).
//!
//! An entry whose lock is free is of a dead process: `list` leaves it out
//! and removes it, and the next agent takes its number.
//!
//! A session that cannot get into the list, or cannot say there what it
//! does, runs no line that acts (see `Seat::working`): nobody would see
//! which window it works, and nobody could stop it from outside.
//!
//! What an entry holds comes from windows and clients, and any program of
//! the person's may write to the folder: each text is cut to `CHARS`, and
//! whoever prints one escapes it.

mod claim;
mod clipboard;
mod entry;
mod files;
mod list;
mod lock;
mod named;
mod seat;
mod turns;

pub use entry::{Entry, Named, State};
pub use files::Files;
pub use list::{Agent, list, stop, stop_one};
pub use named::{Left, Name, Session};
pub use seat::Seat;
pub use turns::Turn;

#[cfg(test)]
mod beside_tests;
#[cfg(test)]
mod claim_tests;
#[cfg(test)]
mod closed_tests;
#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod named_tests;
#[cfg(test)]
mod race_tests;
#[cfg(test)]
mod seat_tests;
#[cfg(test)]
mod several_tests;
#[cfg(test)]
mod turns_tests;
#[cfg(test)]
mod unlisted_tests;

/// The most characters of a client's name, an app's name or a title that
/// the list holds.
const CHARS: usize = 80;
