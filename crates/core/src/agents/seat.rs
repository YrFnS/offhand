//! One agent's place in the list: its number, and what it says of itself.

use std::cell::{Cell, RefCell};
use std::fs::{File, TryLockError};
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use super::claim::Claim;
use super::entry::{self, Entry, Named, State};
use super::{CHARS, failed, lock_file};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::Window;
use crate::text::shorten;

/// The place of this process in the list, from `join` until the last copy
/// of it is dropped or the process ends. A copy is the same place.
#[derive(Clone)]
pub struct Seat(pub(super) Rc<Held>);

/// What one place holds.
pub(super) struct Held {
    pub(super) folder: PathBuf,
    /// As the list has it, or should.
    pub(super) entry: RefCell<Entry>,
    /// Whether the last write of the entry reached the list.
    listed: Cell<bool>,
    /// Whether a look found that somebody asked for a stop. Nothing takes
    /// that back, not even the end of the file that asked.
    asked: Cell<bool>,
    /// The file that asks, by its presence.
    asks: PathBuf,
    /// The window this agent works.
    pub(super) claim: RefCell<Option<Claim>>,
    /// Locked for as long as this lives: what makes the entry true.
    _lock: File,
}

/// The lowest number no living agent has, and its lock.
fn lowest_free(folder: &Path) -> Result<(u32, File), Error> {
    for number in 1..=u32::MAX {
        let path = entry::lock_path(folder, number);
        let lock = lock_file(&path).map_err(|error| failed("opening", &path, &error))?;
        match lock.try_lock() {
            Ok(()) => return Ok((number, lock)),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => return Err(failed("locking", &path, &error)),
        }
    }
    Err(Error::new(ErrorCode::Io, "every agent's number is taken"))
}

impl Seat {
    /// Takes the lowest free number in the list `folder` holds, a folder
    /// that is there, for a session of `client` in `mode` on `desktop`.
    pub fn join(folder: &Path, client: &str, mode: Mode, desktop: Desktop) -> Result<Self, Error> {
        let (number, lock) = lowest_free(folder)?;
        entry::clear(folder, number).map_err(|error| failed("clearing", folder, &error))?;
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let entry = Entry {
            number,
            process: std::process::id(),
            // The keys of a new `RandomState` are the system's random ones.
            token: RandomState::new().hash_one(std::process::id()),
            client: shorten(client, CHARS),
            mode,
            desktop,
            window: None,
            state: State::Ready,
            started: since.map_or(0, |since| since.as_secs()),
        };
        let seat = Self(Rc::new(Held {
            folder: folder.to_path_buf(),
            asks: entry.stop_path(folder),
            entry: RefCell::new(entry),
            listed: Cell::new(false),
            asked: Cell::new(false),
            claim: RefCell::new(None),
            _lock: lock,
        }));
        seat.tell(|_| {})?;
        if seat.listed() {
            Ok(seat)
        } else {
            Err(Error::new(
                ErrorCode::Io,
                format!("{} cannot be written to", folder.display()),
            ))
        }
    }

    pub fn number(&self) -> u32 {
        self.0.entry.borrow().number
    }

    /// Whether the list has this agent as it is. False from a write that
    /// failed until one that works.
    pub fn listed(&self) -> bool {
        self.0.listed.get()
    }

    /// Whether somebody asked this session to stop, now or before.
    pub fn stop_asked(&self) -> bool {
        self.0.stop_asked()
    }

    /// Takes the name the client gives itself.
    pub fn client(&self, name: &str) {
        self.say(|me| me.client = shorten(name, CHARS));
    }

    /// Takes the window the session is bound to.
    pub fn window(&self, window: Option<&Window>) {
        self.say(|me| {
            me.window = window.map(|window| Named {
                app: shorten(&window.app, CHARS),
                title: shorten(&window.title, CHARS),
            });
        });
    }

    /// Says that a batch begins. It fails only when the list goes on saying
    /// otherwise: who asks for a stop then takes the window of this agent
    /// for free (see `claim`), so its lines do not run.
    pub fn working(&self) -> Result<(), Error> {
        self.tell(|me| me.state = State::Working)
    }

    /// Says what the session does while none of its lines runs. A stopped
    /// one runs no line again, so its window is free from here on.
    pub fn rests(&self, state: State) {
        if state == State::Stopped {
            self.0.release();
        }
        self.say(|me| me.state = state);
    }

    /// `tell`, for what may stay as it was in the list.
    fn say(&self, change: impl FnOnce(&mut Entry)) {
        // Nothing hangs on it, and the next one tries again.
        _ = self.tell(change);
    }

    /// Makes `change` to the entry and writes it, unless the list has it
    /// so already.
    fn tell(&self, change: impl FnOnce(&mut Entry)) -> Result<(), Error> {
        let held = &self.0;
        let mut entry = held.entry.borrow_mut();
        let before = entry.clone();
        change(&mut entry);
        if held.listed.get() && *entry == before {
            return Ok(());
        }
        held.listed.set(false);
        let written = entry.write(&held.folder);
        let written = written.map_err(|error| failed("writing to", &held.folder, &error))?;
        held.listed.set(written);
        Ok(())
    }
}

impl Held {
    /// It asks the system whether one file is there, and reads nothing.
    pub(super) fn stop_asked(&self) -> bool {
        if !self.asked.get() && self.asks.exists() {
            self.asked.set(true);
        }
        self.asked.get()
    }
}

impl Drop for Held {
    /// The files first, and the lock with the fields after: what is there
    /// without its lock would be a dead agent's.
    fn drop(&mut self) {
        self.release();
        _ = entry::clear(&self.folder, self.entry.borrow().number);
    }
}
