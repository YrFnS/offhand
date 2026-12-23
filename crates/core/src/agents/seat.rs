//! One agent's place in the list: its number, and what it says of itself.

use std::cell::{Cell, OnceCell, RefCell};
use std::fs::{File, TryLockError};
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::CHARS;
use super::claim::Claim;
use super::entry::{self, Entry, Named, State};
use super::files::{Files, a_moment, failed};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::Window;
use crate::text::shorten;

/// How long the start of a batch waits for a file of the list that another
/// program has open. A virus scanner may take longer than `a_moment`.
const AT_LENGTH: Duration = Duration::from_millis(200);

/// This session as one agent of the list, until the last copy of it is
/// dropped or the process ends. A copy is the same agent.
#[derive(Clone)]
pub struct Seat(pub(super) Rc<Held>);

/// What one agent holds.
pub(super) struct Held {
    /// Where the list is, asked at each try to get into it.
    files: Box<dyn Fn() -> Result<Files, Error>>,
    /// None until it got into the list.
    place: OnceCell<Place>,
    /// As the list has it, or should. Its number is 0 without a place.
    pub(super) entry: RefCell<Entry>,
    /// Why the list does not have the entry as it is, when it does not.
    trouble: RefCell<Option<Error>>,
    /// Whether a look found that somebody asked for a stop. Nothing takes
    /// that back, not even the end of the file that asked.
    asked: Cell<bool>,
    /// The window this agent works.
    pub(super) claim: RefCell<Option<Claim>>,
}

/// The place an agent has in the list.
struct Place {
    files: Files,
    /// The file that asks for a stop, by its presence.
    asks: PathBuf,
    /// Locked for as long as this lives: what makes the entry true.
    _lock: File,
}

/// The lowest number no living agent has, and its lock.
fn lowest_free(files: &Files) -> Result<(u32, File), Error> {
    for number in 1..=u32::MAX {
        let path = entry::lock_path(files.folder(), number);
        let lock = files.lock(&path);
        let lock = lock.map_err(|error| failed("opening", &path, &error))?;
        match lock.try_lock() {
            Ok(()) => return Ok((number, lock)),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => return Err(failed("locking", &path, &error)),
        }
    }
    Err(Error::new(ErrorCode::Io, "every agent's number is taken"))
}

impl Seat {
    /// A session of `client` in `mode` on `desktop`, in the list `files`
    /// gives with the lowest free number. When that fails, `listed` says
    /// why, and `working` tries again.
    pub fn new(
        client: &str,
        mode: Mode,
        desktop: Desktop,
        files: impl Fn() -> Result<Files, Error> + 'static,
    ) -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let entry = Entry {
            number: 0,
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
            files: Box::new(files),
            place: OnceCell::new(),
            entry: RefCell::new(entry),
            trouble: RefCell::new(None),
            asked: Cell::new(false),
            claim: RefCell::new(None),
        }));
        // `listed` keeps what became of it.
        _ = seat.enter(|_| {});
        seat
    }

    /// Its number, while the list has this agent as it is. Otherwise what
    /// failed when that was last tried.
    pub fn listed(&self) -> Result<u32, Error> {
        match &*self.0.trouble.borrow() {
            None => Ok(self.0.entry.borrow().number),
            Some(error) => Err(error.clone()),
        }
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

    /// Says that a batch begins, and gets into the list first when it is
    /// not there. `refused` when the list does not say so then, and no line
    /// that acts may run: nobody would see which window it works, `offhand
    /// stop` would not reach it, and once a stop was asked for its window
    /// would pass for free (see `claim`).
    pub fn working(&self) -> Result<(), Error> {
        self.enter(|me| me.state = State::Working).map_err(|error| {
            Error::new(
                ErrorCode::Refused,
                format!(
                    "nothing was run, since this session is not in the list of agents: nobody \
                     could see which window it works, or stop it with `offhand stop`. The next \
                     line that acts tries again; when it fails too, tell the person. What \
                     failed: {}",
                    error.message
                ),
            )
        })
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
        _ = self.tell(a_moment(), change);
    }

    /// `tell`, with a place in the list, which it takes when it has none.
    fn enter(&self, change: impl FnOnce(&mut Entry)) -> Result<(), Error> {
        let until = Instant::now() + AT_LENGTH;
        if let Err(error) = self.0.take_place(until) {
            *self.0.trouble.borrow_mut() = Some(error.clone());
            return Err(error);
        }
        self.tell(until, change)
    }

    /// Makes `change` to the entry and writes it, unless the list has it
    /// so already. Without a place the change waits for one.
    fn tell(&self, until: Instant, change: impl FnOnce(&mut Entry)) -> Result<(), Error> {
        let held = &self.0;
        let (mut entry, mut trouble) = (held.entry.borrow_mut(), held.trouble.borrow_mut());
        let before = entry.clone();
        change(&mut entry);
        let files = held.files()?;
        if trouble.is_none() && *entry == before {
            return Ok(());
        }
        let written = entry.write(files, until);
        let written = written.map_err(|error| failed("writing to", files.folder(), &error));
        *trouble = written.as_ref().err().cloned();
        written
    }
}

impl Held {
    /// Gets a number in the list, unless it has one.
    fn take_place(&self, until: Instant) -> Result<(), Error> {
        if self.place.get().is_some() {
            return Ok(());
        }
        let files = (self.files)()?;
        let folder = files.folder();
        let (number, lock) = lowest_free(&files)?;
        entry::clear(folder, number).map_err(|error| failed("clearing", folder, &error))?;
        let mut entry = self.entry.borrow_mut();
        let token = entry::token_path(folder, number, entry.token);
        let written = files.write(&token, b"", until);
        written.map_err(|error| failed("writing", &token, &error))?;
        entry.number = number;
        let asks = entry::stop_path(folder, number, entry.token);
        let _: &Place = self.place.get_or_init(|| Place {
            files,
            asks,
            _lock: lock,
        });
        // The entry itself is still to be written.
        *self.trouble.borrow_mut() = Some(Error::new(ErrorCode::Io, "nothing was written yet"));
        Ok(())
    }

    /// The files of the list it has a place in.
    pub(super) fn files(&self) -> Result<&Files, Error> {
        let place = self.place.get().map(|place| &place.files);
        place.ok_or_else(|| Error::new(ErrorCode::Io, "it has no place in the list of agents"))
    }

    /// It asks the system whether one file is there, and reads nothing.
    pub(super) fn stop_asked(&self) -> bool {
        let asks = |place: &Place| place.asks.exists();
        if !self.asked.get() && self.place.get().is_some_and(asks) {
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
        if let Ok(files) = self.files() {
            _ = entry::clear(files.folder(), self.entry.borrow().number);
        }
    }
}
