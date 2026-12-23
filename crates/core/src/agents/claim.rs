//! One window belongs to one agent.
//!
//! An agent claims the window a batch is about to act on, and holds the
//! claim for as long as its session lasts. The claim is a lock on one file
//! for each window handle, so two that ask at once get one yes, and the
//! claim of a process that died is free. The windows a claimed window owns,
//! its menus and dialogs, go with it.
//!
//! These files are made, removed and looked through only by who holds the
//! `door`, a lock taken for the moment it needs: a file that is removed
//! while another process has it open would else be two files, each locked
//! by an agent that takes itself for the only one.
//!
//! A session the person stopped runs no line again, and its process may
//! live on for hours, waiting for its client. So its window is free. The
//! session lets go of it when it sees the stop (`Seat::rests`). One that
//! waits for its client does not see a stop from outside, and there the
//! next agent takes the window: when the stop was asked for, and the list
//! then does not say that a batch runs. A session says so before it looks
//! for a stop, and it looks before each line, so one that said nothing by
//! then finds the stop before its first line.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::entry::{self, Entry, State};
use super::files::{Files, PAUSE, a_moment, failed, patiently, remove};
use super::seat::{Held, Seat};
use crate::error::{Error, ErrorCode};
use crate::platform::WindowHandle;
use crate::text::{printable, quote};

/// How long an agent waits at the door. Who is inside needs a millisecond
/// or a few.
const AT_THE_DOOR: Duration = Duration::from_secs(1);

/// A window as the files name it: `window-103`, or `window-7-103` for the
/// window 103 of the display 7, where each display numbers its own.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Numbered {
    display: Option<u16>,
    window: WindowHandle,
}

/// The window an agent works.
pub(super) struct Claim {
    window: Numbered,
    /// Locked for as long as the claim holds.
    _lock: File,
}

/// Whose claim a window's lock is, written beside it.
#[derive(Serialize, Deserialize)]
struct Owner {
    number: u32,
    token: u64,
}

/// What a platform says a window owns (`Platform::owned`).
type Owned<'a> = &'a mut dyn FnMut(WindowHandle) -> Result<Vec<WindowHandle>, Error>;

/// The lock file of `window`, and the one that says whose the lock is.
fn paths(folder: &Path, window: Numbered) -> (PathBuf, PathBuf) {
    let display = window.display.map(|display| format!("{display}-"));
    let (display, window) = (display.unwrap_or_default(), window.window.0);
    let file = |kind: &str| folder.join(format!("window-{display}{window}.{kind}"));
    (file("lock"), file("json"))
}

/// The lock on `path`. None while another holds it.
fn locked(files: &Files, path: &Path) -> Result<Option<File>, Error> {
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
fn erase(folder: &Path, window: Numbered) -> Result<(), Error> {
    let (lock, owner) = paths(folder, window);
    for path in [owner, lock] {
        remove(&path).map_err(|error| failed("removing", &path, &error))?;
    }
    Ok(())
}

/// The agent whose claim `window` is, as the list has it.
fn holder(folder: &Path, window: Numbered) -> Option<Entry> {
    let text = patiently(|| fs::read(paths(folder, window).1)).ok()?;
    let owner: Owner = serde_json::from_slice(&text).ok()?;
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
fn take(files: &Files, window: Numbered) -> Result<Option<File>, Error> {
    let folder = files.folder();
    let (path, _) = paths(folder, window);
    let lock = locked(files, &path)?;
    if lock.is_some() || !holder(folder, window).is_some_and(|agent| is_done(folder, &agent)) {
        return Ok(lock);
    }
    // Its process keeps the old file locked, under no name from here on.
    erase(folder, window)?;
    locked(files, &path)
}

/// The windows of the display of `window`, but itself, that agents work, at
/// the door. What agents that are gone left of any window is removed. Any program may put a file
/// here, so one that goes wrong costs its own window and no other.
fn others(files: &Files, window: Numbered) -> Result<Vec<WindowHandle>, Error> {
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
        if other == window {
            continue;
        }
        match take(files, other) {
            // Removed before the lock goes. What stays is free all the same.
            Ok(Some(_lock)) => _ = erase(folder, other),
            // A directory is nobody's lock. A file that cannot be opened
            // may be somebody's.
            Err(_) if paths(folder, other).0.is_dir() => {}
            Ok(None) | Err(_) if other.display == window.display => worked.push(other.window),
            Ok(None) | Err(_) => {}
        }
    }
    Ok(worked)
}

/// The one of `others` that owns `window` or that `window` owns. A window
/// that is gone, or on another desktop, owns nothing on this one.
fn goes_with(
    window: WindowHandle,
    others: Vec<WindowHandle>,
    owned: Owned<'_>,
) -> Result<Option<WindowHandle>, Error> {
    let mut owned = |of| match owned(of) {
        Err(gone) if gone.code == ErrorCode::StaleRef => Ok(Vec::new()),
        answer => answer,
    };
    if others.is_empty() {
        return Ok(None);
    }
    let mine = owned(window)?;
    for other in others {
        if mine.contains(&other) || owned(other)?.contains(&window) {
            return Ok(Some(other));
        }
    }
    Ok(None)
}

impl Seat {
    /// Whether this agent works `window`.
    pub fn holds(&self, window: WindowHandle) -> bool {
        let claim = self.0.claim.borrow();
        claim
            .as_ref()
            .is_some_and(|claim| claim.window.window == window)
    }

    /// Claims `window` for this agent, for as long as its session lasts or
    /// until it claims another. `refused` while another agent works it, or
    /// works the window it goes with, and another error when that cannot be told:
    /// in both cases the caller runs nothing on it. `owned` is asked only
    /// when another agent works some window. `display` is what
    /// `Platform::display_number` answers.
    pub fn claim(
        &self,
        display: Option<u16>,
        window: WindowHandle,
        owned: Owned<'_>,
    ) -> Result<(), Error> {
        if self.holds(window) {
            return Ok(());
        }
        match self.taken(Numbered { display, window }, owned) {
            Ok(None) => Ok(()),
            Ok(Some(other)) => {
                let refusal = self.refusal(
                    window,
                    Numbered {
                        display,
                        window: other,
                    },
                );
                self.0.release();
                Err(refusal)
            }
            Err(error) => {
                self.0.release();
                Err(error.context(
                    "nothing was run, since it cannot be told whether another agent works this \
                     window",
                ))
            }
        }
    }

    /// Takes `window`, or names the window another agent works that keeps
    /// it from being taken: itself, or the one it goes with.
    fn taken(&self, window: Numbered, owned: Owned<'_>) -> Result<Option<WindowHandle>, Error> {
        let held = &self.0;
        let files = held.files()?;
        let door = door(files)?;
        // A session is one window: the one it worked before is free.
        held.let_go();
        let Some(lock) = take(files, window)? else {
            return Ok(Some(window.window));
        };
        let me = {
            let entry = held.entry.borrow();
            serde_json::json!(Owner {
                number: entry.number,
                token: entry.token,
            })
        };
        let (_, owner) = paths(files.folder(), window);
        let written = files.write(&owner, me.to_string().as_bytes(), a_moment());
        written.map_err(|error| failed("writing", &owner, &error))?;
        let others = others(files, window)?;
        *held.claim.borrow_mut() = Some(Claim {
            window,
            _lock: lock,
        });
        drop(door);
        // Not at the door: a platform may take its time. Of two agents that
        // claim windows of which one owns the other, the later sees the
        // earlier here.
        goes_with(window.window, others, owned)
    }

    /// Why `window` is not to be worked: an agent works `other`.
    fn refusal(&self, window: WindowHandle, other: Numbered) -> Error {
        let named = self.0.entry.borrow().window.as_ref().map(|named| {
            let quoted = |text: &str| quote(text, usize::MAX);
            format!(" {} {}", quoted(&named.app), quoted(&named.title))
        });
        let named = named.unwrap_or_default();
        let with = if other.window == window {
            String::new()
        } else {
            format!(" goes with the window {}, which", other.window.0)
        };
        let holder = (self.0.files().ok()).and_then(|files| holder(files.folder(), other));
        let (agent, whom) = holder.map_or_else(
            || ("another agent".to_owned(), "that agent".to_owned()),
            |agent| {
                let whom = format!("agent {}", agent.number);
                (format!("{whom} ({})", printable(&agent.client)), whom)
            },
        );
        Error::new(
            ErrorCode::Refused,
            format!(
                "the window {}{named}{with} is being worked by {agent}; nothing was run. It is \
                 free once {whom} ends or the person stops it; a session that can choose its \
                 window may work another",
                window.0
            ),
        )
    }
}

impl Held {
    /// Frees the window this agent works, if it works one. The files of
    /// one that waits at the door in vain stay for the next claim to clear
    /// away, and the lock goes all the same.
    pub(super) fn release(&self) {
        if self.claim.borrow().is_none() {
            return;
        }
        match self.files().and_then(door) {
            Ok(_door) => self.let_go(),
            Err(_) => _ = self.claim.take(),
        }
    }

    /// `release`, at the door.
    fn let_go(&self) {
        let Some(claim) = self.claim.take() else {
            return;
        };
        // Once a stop was asked for, the files of that name may be of the
        // agent that took the window after this one (see `take`).
        if !self.stop_asked()
            && let Ok(files) = self.files()
        {
            _ = erase(files.folder(), claim.window);
        }
    }
}
