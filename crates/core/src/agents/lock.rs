//! The files of the windows that agents work: a lock for each, and beside it
//! whose it is (see `claim`).

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::claim::Makes;
use super::entry::{self, Entry, State};
use super::files::{Files, PAUSE, failed, patiently, remove};
use crate::error::{Error, ErrorCode};
use crate::platform::{MadeBy, WindowHandle};

/// How long an agent waits at the door. Who is inside needs a millisecond
/// or a few.
const AT_THE_DOOR: Duration = Duration::from_secs(1);

/// A window as the files name it: `window-103`, or `window-7-103` for the
/// window 103 of the display 7, where each display numbers its own.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Numbered {
    pub(super) display: Option<u16>,
    pub(super) window: WindowHandle,
}

/// A window an agent works.
pub(super) struct Claim {
    pub(super) window: Numbered,
    /// What the file beside the lock says.
    pub(super) owner: Owner,
    /// Locked for as long as the claim holds.
    pub(super) _lock: File,
}

/// Whose claim a window's lock is, written beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Owner {
    number: u32,
    token: u64,
    /// The process that made the window, and when it started. None where the
    /// system did not say, and in what an older offhand wrote.
    #[serde(default)]
    made: Option<(u32, u64)>,
}

impl Owner {
    pub(super) const fn new(number: u32, token: u64, made: MadeBy) -> Self {
        let made = match made {
            MadeBy::Process { id, started } => Some((id, started)),
            MadeBy::Gone | MadeBy::Unknown => None,
        };
        Self {
            number,
            token,
            made,
        }
    }

    pub(super) fn to_json(&self) -> String {
        serde_json::json!(self).to_string()
    }

    /// Whether the window claimed closed, when `now` made the one that has
    /// its handle.
    pub(super) fn closed(&self, now: MadeBy) -> bool {
        match now {
            MadeBy::Gone => true,
            MadeBy::Unknown => false,
            MadeBy::Process { id, started } => self.made.is_some_and(|made| made != (id, started)),
        }
    }
}

/// The lock file of `window`, and the one that says whose the lock is.
pub(super) fn paths(folder: &Path, window: Numbered) -> (PathBuf, PathBuf) {
    let display = window.display.map(|display| format!("{display}-"));
    let (display, window) = (display.unwrap_or_default(), window.window.0);
    let file = |kind: &str| folder.join(format!("window-{display}{window}.{kind}"));
    (file("lock"), file("json"))
}

/// The lock on `path`. None while another holds it.
pub(super) fn locked(files: &Files, path: &Path) -> Result<Option<File>, Error> {
    let file = files.lock(path);
    let file = file.map_err(|error| failed("opening", path, &error))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(failed("locking", path, &error)),
    }
}

/// The door, held until it is dropped.
pub(super) fn door(files: &Files) -> Result<File, Error> {
    let (path, until) = (
        files.folder().join("door.lock"),
        Instant::now() + AT_THE_DOOR,
    );
    loop {
        if let Some(door) = locked(files, &path)? {
            return Ok(door);
        }
        if Instant::now() >= until {
            return Err(Error::new(
                ErrorCode::Io,
                format!("another offhand process keeps {} locked", path.display()),
            ));
        }
        sleep(PAUSE);
    }
}

/// Removes the files of `window`, at the door.
pub(super) fn erase(folder: &Path, window: Numbered) -> Result<(), Error> {
    let (lock, owner) = paths(folder, window);
    for path in [owner, lock] {
        remove(&path).map_err(|error| failed("removing", &path, &error))?;
    }
    Ok(())
}

/// Whose claim `window` is, by the file beside the lock.
pub(super) fn owner(folder: &Path, window: Numbered) -> Option<Owner> {
    let text = patiently(|| fs::read(paths(folder, window).1)).ok()?;
    serde_json::from_slice(&text).ok()
}

/// The agent whose claim `window` is, as the list has it.
pub(super) fn holder(folder: &Path, window: Numbered) -> Option<Entry> {
    let owner = owner(folder, window)?;
    entry::read(folder, owner.number).filter(|entry| entry.token == owner.token)
}

/// Whether `agent` runs no line now and never will again: it was asked to
/// stop, and after that no batch of it runs. The order is what makes this
/// sure (see the module's note).
fn is_done(folder: &Path, agent: &Entry) -> bool {
    agent.stop_asked(folder)
        && entry::read(folder, agent.number)
            .is_some_and(|now| now.token == agent.token && now.state != State::Working)
}

/// The lock of `window`, at the door. None while an agent works it.
pub(super) fn take(
    files: &Files,
    window: Numbered,
    made_by: Makes<'_>,
) -> Result<Option<File>, Error> {
    let folder = files.folder();
    let (path, _) = paths(folder, window);
    let lock = locked(files, &path)?;
    if lock.is_some() {
        return Ok(lock);
    }
    let done = holder(folder, window).is_some_and(|agent| is_done(folder, &agent));
    let mut closed = || owner(folder, window).is_some_and(|by| by.closed(made_by(window.window)));
    if !done && !closed() {
        return Ok(None);
    }
    // Its process keeps the old file locked, under no name from here on.
    erase(folder, window)?;
    locked(files, &path)
}

/// The windows of the display `display` that agents work, but `mine`, at
/// the door. What agents that are gone left of any window is removed, and
/// the claim on one of this display that closed. Any
/// program may put a file here, so one that goes wrong costs its own window
/// and no other.
pub(super) fn others(
    files: &Files,
    display: Option<u16>,
    mine: &[Numbered],
    made_by: Makes<'_>,
) -> Result<Vec<WindowHandle>, Error> {
    let folder = files.folder();
    let names = entry::names(folder).map_err(|error| failed("reading", folder, &error))?;
    let handle = |name: &str| {
        let name = name.strip_prefix("window-")?.strip_suffix(".lock")?;
        let (display, window) = match name.split_once('-') {
            Some((display, window)) => (Some(display.parse().ok()?), window),
            None => (None, name),
        };
        let window = WindowHandle(window.parse().ok()?);
        Some(Numbered { display, window })
    };
    let mut worked = Vec::new();
    for other in names.iter().filter_map(|name| handle(name)) {
        if mine.contains(&other) {
            continue;
        }
        // Of a window of another display nothing is known here.
        let mut made = |window| match other.display == display {
            true => made_by(window),
            false => MadeBy::Unknown,
        };
        match take(files, other, &mut made) {
            // Removed before the lock goes. What stays is free all the same.
            Ok(Some(_lock)) => _ = erase(folder, other),
            // A directory is nobody's lock. A file that cannot be opened
            // may be somebody's.
            Err(_) if paths(folder, other).0.is_dir() => {}
            Ok(None) | Err(_) if other.display == display => worked.push(other.window),
            Ok(None) | Err(_) => {}
        }
    }
    Ok(worked)
}
