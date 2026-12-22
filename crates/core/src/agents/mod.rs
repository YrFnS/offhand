//! Several agents on one computer: the list they share.
//!
//! Each agent is an offhand process of its own, and nothing runs beside
//! them to keep a list. So the list is a folder, and what makes an entry
//! true is a lock the system lets go of when its process ends, however it
//! ends. For agent 2 the folder holds:
//!
//! - `2.lock`, which its process holds locked for as long as it lives;
//! - `2.json`, what it says of itself (see `Entry`), written whole and
//!   swapped in by a rename, so that nobody reads half of one;
//! - `2.<token>.stop`, once somebody asked it to stop (see `stop`). The
//!   token is of that one session, so a later agent 2 is not stopped by it;
//!
//! and for the window with the handle 103, which an agent works,
//! `window-103.lock` and `window-103.json` (see `claim`).
//!
//! An entry whose lock is free is of a dead process: `list` leaves it out
//! and removes it, and the next agent takes its number.
//!
//! What an entry holds comes from windows and clients, and any program of
//! the person's may write to the folder: each text is cut to `CHARS`, and
//! whoever prints one escapes it.

mod claim;
mod entry;
mod list;
mod seat;

pub use entry::{Entry, Named, State};
pub use list::{list, stop};
pub use seat::Seat;

#[cfg(test)]
mod claim_tests;
#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod race_tests;
#[cfg(test)]
mod seat_tests;

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use crate::error::{Error, ErrorCode};

/// The most characters of a client's name, an app's name or a title that
/// the list holds.
const CHARS: usize = 80;

/// How often a file another program has open for a moment, as a virus
/// scanner does, is tried again, and how long after.
const TRIES: usize = 5;
const PAUSE: Duration = Duration::from_millis(2);

/// The lock file `path`, made when it is not there. It is never written.
fn lock_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    patiently(|| options.open(path))
}

/// `run`, again after a pause when it fails, unless it fails because the
/// file is not there.
fn patiently<T>(mut run: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 1..TRIES {
        match run() {
            Err(error) if error.kind() != io::ErrorKind::NotFound => sleep(PAUSE),
            done => return done,
        }
    }
    run()
}

/// Removes `path`; one that is not there is removed already.
fn remove(path: &Path) -> io::Result<()> {
    match patiently(|| std::fs::remove_file(path)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// The error of a file of the list that failed.
fn failed(what: &str, path: &Path, error: &io::Error) -> Error {
    Error::new(ErrorCode::Io, format!("{what} {}: {error}", path.display()))
}
