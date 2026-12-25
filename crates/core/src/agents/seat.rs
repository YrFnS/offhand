//! One agent's place in the list: its number, and what it says of itself.

use std::fs::{File, TryLockError};
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::CHARS;
use super::claim::Claim;
use super::entry::{self, Entry, Named, State};
use super::files::{Files, a_moment, failed};
use crate::desktop::Desktops;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{Window, WindowHandle};
use crate::text::shorten;

/// How long the start of a batch waits for a file of the list that another
/// program has open. A virus scanner may take longer than `a_moment`.
const AT_LENGTH: Duration = Duration::from_millis(200);

/// This session as one agent of the list, until the last copy of it is
/// dropped or the process ends. A copy is the same session, and a seat
/// `beside` it another session of the same agent.
#[derive(Clone)]
pub struct Seat(pub(super) Arc<Part>);

/// One session's part in its agent.
pub(super) struct Part {
    pub(super) held: Arc<Held>,
    /// Where `Told::parts` has it.
    pub(super) index: usize,
}

/// What one agent holds.
pub(super) struct Held {
    /// Where the list is, asked at each try to get into it.
    files: Box<dyn Fn() -> Result<Files, Error> + Send + Sync>,
    /// None until it got into the list.
    place: OnceLock<Place>,
    /// Whether a look found that somebody asked for a stop. Nothing takes
    /// that back, not even the end of the file that asked.
    asked: AtomicBool,
    told: Mutex<Told>,
}

/// What an agent and each of its sessions say. Nothing that asks a
/// platform, or waits for another agent, is done while this is locked.
pub(super) struct Told {
    /// As the list has it, or should. Its number is 0 without a place.
    pub(super) entry: Entry,
    /// Why the list does not have the entry as it is, when it does not.
    trouble: Option<Error>,
    /// Each session of the agent. None for one that ended.
    parts: Vec<Option<Doing>>,
}

/// What one session of an agent does.
pub(super) struct Doing {
    /// The windows it has, the current one first.
    pub(super) windows: Vec<(WindowHandle, Named)>,
    state: State,
    /// Those it worked.
    pub(super) claims: Vec<Claim>,
}

impl Told {
    /// What the session `index` does. None once it ended.
    pub(super) fn part(&mut self, index: usize) -> Option<&mut Doing> {
        self.parts.get_mut(index)?.as_mut()
    }

    /// Adds a session that does nothing yet, and gives its index.
    fn adds_part(&mut self) -> usize {
        self.parts.push(Some(Doing {
            windows: Vec::new(),
            state: State::Ready,
            claims: Vec::new(),
        }));
        self.parts.len() - 1
    }

    /// Puts together what the sessions do. The agent works while one of
    /// them does: `claim` lets another agent take a window of a stopped one
    /// that does not. Short of that, a stop and then a pause outrank rest.
    fn sums_up(&mut self) {
        let doing = || self.parts.iter().flatten();
        let ranked = [State::Working, State::Stopped, State::Paused];
        let state = ranked
            .into_iter()
            .find(|state| doing().any(|part| part.state == *state));
        let mut windows = doing().flat_map(Doing::told);
        self.entry.window = windows.next();
        self.entry.other_windows = windows.collect();
        self.entry.state = state.unwrap_or(State::Ready);
    }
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
        desktop: impl Into<Desktops>,
        files: impl Fn() -> Result<Files, Error> + Send + Sync + 'static,
    ) -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let entry = Entry {
            number: 0,
            process: std::process::id(),
            // The keys of a new `RandomState` are the system's random ones.
            token: RandomState::new().hash_one(std::process::id()),
            client: shorten(client, CHARS),
            mode,
            desktop: desktop.into(),
            window: None,
            other_windows: Vec::new(),
            state: State::Ready,
            started: since.map_or(0, |since| since.as_secs()),
        };
        let held = Arc::new(Held {
            files: Box::new(files),
            place: OnceLock::new(),
            asked: AtomicBool::new(false),
            told: Mutex::new(Told {
                entry,
                trouble: None,
                parts: Vec::new(),
            }),
        });
        let seat = held.seat();
        // `listed` keeps what became of it.
        _ = seat.enter(|_, _| {});
        seat
    }

    /// The seat of one more session of this same agent, on another thread
    /// of the process: it has the same number and is stopped with it, and
    /// claims windows of its own.
    #[must_use]
    pub fn beside(&self) -> Self {
        self.0.held.seat()
    }

    /// Its number, while the list has this agent as it is. Otherwise what
    /// failed when that was last tried.
    pub fn listed(&self) -> Result<u32, Error> {
        let told = self.0.held.told();
        match &told.trouble {
            None => Ok(told.entry.number),
            Some(error) => Err(error.clone()),
        }
    }

    /// Whether somebody asked this session to stop, now or before.
    pub fn stop_asked(&self) -> bool {
        self.0.held.stop_asked()
    }

    /// Takes the name the client gives itself.
    pub fn client(&self, name: &str) {
        self.say(|entry, _| entry.client = shorten(name, CHARS));
    }

    /// Takes the windows the session has, the current one first. Any other
    /// that it worked is free from here on.
    pub fn windows(&self, windows: &[&Window]) {
        let named = |window: &&Window| {
            let [app, title] = [&window.app, &window.title].map(|text| shorten(text, CHARS));
            let named = Named {
                app,
                title,
                claimed: false,
            };
            (window.handle, named)
        };
        self.say(|_, me| me.windows = windows.iter().map(named).collect());
        let has = |claimed| windows.iter().any(|window| window.handle == claimed);
        self.0.held.release(self.0.index, |claimed| !has(claimed));
    }

    /// Says that a batch begins, and gets into the list first when it is
    /// not there. `refused` when the list does not say so then, and no line
    /// that acts may run: nobody would see which window it works, `offhand
    /// stop` would not reach it, and once a stop was asked for its window
    /// would pass for free (see `claim`).
    pub fn working(&self) -> Result<(), Error> {
        let told = self.enter(|_, me| me.state = State::Working);
        told.map_err(|error| {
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
    /// one runs no line again, and neither does another session of the
    /// agent, so the windows of each that runs none now are free from here on.
    pub fn rests(&self, state: State) {
        if state == State::Stopped {
            self.0.held.release_all_but_working(self.0.index);
        }
        self.say(|_, me| me.state = state);
    }

    /// `tell`, for what may stay as it was in the list.
    pub(super) fn say(&self, change: impl FnOnce(&mut Entry, &mut Doing)) {
        // Nothing hangs on it, and the next one tries again.
        _ = self.tell(a_moment(), change);
    }

    /// `tell`, with a place in the list, which it takes when it has none.
    fn enter(&self, change: impl FnOnce(&mut Entry, &mut Doing)) -> Result<(), Error> {
        let until = Instant::now() + AT_LENGTH;
        self.0.held.take_place(until)?;
        self.tell(until, change)
    }

    /// Makes `change` to what the agent and this session say, and writes
    /// the entry, unless the list has it so already. Without a place the
    /// change waits for one.
    fn tell(
        &self,
        until: Instant,
        change: impl FnOnce(&mut Entry, &mut Doing),
    ) -> Result<(), Error> {
        self.0.held.tell(until, |told| {
            let part = told.parts.get_mut(self.0.index).and_then(Option::as_mut);
            // It has one for as long as this seat lives.
            if let Some(part) = part {
                change(&mut told.entry, part);
            }
        })
    }
}

impl Drop for Part {
    /// The session ended. What is left of its agent says so.
    fn drop(&mut self) {
        self.held.release(self.index, |_| true);
        let more = {
            let mut told = self.held.told();
            if let Some(part) = told.parts.get_mut(self.index) {
                *part = None;
            }
            told.parts.iter().any(Option::is_some)
        };
        if more {
            _ = self.held.tell(a_moment(), |_| {});
        }
    }
}

impl Held {
    fn seat(self: &Arc<Self>) -> Seat {
        let index = self.told().adds_part();
        let held = self.clone();
        Seat(Arc::new(Part { held, index }))
    }

    pub(super) fn told(&self) -> MutexGuard<'_, Told> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `Seat::tell`, for any change.
    fn tell(&self, until: Instant, change: impl FnOnce(&mut Told)) -> Result<(), Error> {
        let mut told = self.told();
        let before = told.entry.clone();
        change(&mut told);
        told.sums_up();
        let files = self.files()?;
        if told.trouble.is_none() && told.entry == before {
            return Ok(());
        }
        let written = told.entry.write(files, until);
        let written = written.map_err(|error| failed("writing to", files.folder(), &error));
        told.trouble = written.as_ref().err().cloned();
        written
    }

    /// Frees the windows of the session `stopped`, and of every other that
    /// runs no batch now.
    fn release_all_but_working(&self, stopped: usize) {
        let rests = |(index, part): (usize, &Option<Doing>)| {
            let rests = |part: &Doing| index == stopped || part.state != State::Working;
            part.as_ref().is_some_and(rests).then_some(index)
        };
        let resting: Vec<usize> = (self.told().parts.iter().enumerate())
            .filter_map(rests)
            .collect();
        for index in resting {
            self.release(index, |_| true);
        }
    }

    /// Gets a number in the list, unless it has one.
    fn take_place(&self, until: Instant) -> Result<(), Error> {
        let mut told = self.told();
        let taken = self.take_place_as(&mut told.entry, until);
        // The entry itself is still to be written once it has one.
        match &taken {
            Ok(false) => {}
            Ok(true) => told.trouble = Some(Error::new(ErrorCode::Io, "nothing was written yet")),
            Err(error) => told.trouble = Some(error.clone()),
        }
        taken.map(|_| ())
    }

    /// `take_place` for `entry`, and whether it had none before.
    fn take_place_as(&self, entry: &mut Entry, until: Instant) -> Result<bool, Error> {
        if self.place.get().is_some() {
            return Ok(false);
        }
        let files = (self.files)()?;
        let folder = files.folder();
        let (number, lock) = lowest_free(&files)?;
        entry::clear(folder, number).map_err(|error| failed("clearing", folder, &error))?;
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
        Ok(true)
    }

    /// The files of the list it has a place in.
    pub(super) fn files(&self) -> Result<&Files, Error> {
        let place = self.place.get().map(|place| &place.files);
        place.ok_or_else(|| Error::new(ErrorCode::Io, "it has no place in the list of agents"))
    }

    /// It asks the system whether one file is there, and reads nothing.
    pub(super) fn stop_asked(&self) -> bool {
        let asks = |place: &Place| place.asks.exists();
        if !self.asked.load(SeqCst) && self.place.get().is_some_and(asks) {
            self.asked.store(true, SeqCst);
        }
        self.asked.load(SeqCst)
    }
}

impl Drop for Held {
    /// The files first, and the lock with the fields after: what is there
    /// without its lock would be a dead agent's. Each session let go of its
    /// windows as it ended.
    fn drop(&mut self) {
        if let Ok(files) = self.files() {
            _ = entry::clear(files.folder(), self.told().entry.number);
        }
    }
}
