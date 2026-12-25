//! Sessions with a name, which another process can go on with.
//!
//! A session has no name until its caller gives it one, and then two files
//! more, for the name `orders`: `session-orders.lock`, which its process holds
//! locked, and `session-orders.json`, what a later process needs to go on: the
//! handles of its windows, the app of each and the process that made it, and
//! how many lines the session has taken up (`Left`). No title is in it, and
//! nothing of what was read, done or allowed: whoever goes on reads its window
//! anew, and asks the person anew.
//!
//! These files are the only ones of the list that stay when a process ends,
//! and they stay no longer than they are of use: once each of its windows is
//! closed, the next look removes them (`names`). A system gives the handle of a
//! closed window to a new one, so a window counts as the one that was left
//! only while the same process has it. A session that the person stopped is
//! over, and its name goes at once.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::claim::Makes;
use super::entry;
use super::files::{Files, a_moment, failed, patiently, remove};
use super::lock::{door, locked};
use super::seat::Seat;
use crate::error::{Error, ErrorCode};
use crate::platform::{MadeBy, Window, WindowHandle};

/// The most characters of a name.
const LONGEST: usize = 40;

/// A window as a later process finds it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    window: u64,
    app: String,
    /// The process that made it, and when that started.
    made: Option<(u32, u64)>,
}

/// What a session with a name leaves for a later process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    /// The display whose windows these are, where each numbers its own.
    display: Option<u16>,
    /// The current one first.
    windows: Vec<Kept>,
    /// How many lines the session has taken up (`limits.session_lines`).
    pub lines: usize,
}

const fn process(made: MadeBy) -> Option<(u32, u64)> {
    match made {
        MadeBy::Process { id, started } => Some((id, started)),
        MadeBy::Gone | MadeBy::Unknown => None,
    }
}

impl Left {
    /// `windows` of `display`, the current one first.
    pub fn new(
        display: Option<u16>,
        windows: &[&Window],
        made_by: Makes<'_>,
        lines: usize,
    ) -> Self {
        let kept = |window: &&Window| Kept {
            window: window.handle.0,
            app: window.app.clone(),
            made: process(made_by(window.handle)),
        };
        Self {
            display,
            windows: windows.iter().map(kept).collect(),
            lines,
        }
    }

    /// Whether its windows are of `display`.
    pub fn is_of(&self, display: Option<u16>) -> bool {
        self.display == display
    }

    /// The app of its current window.
    pub fn app(&self) -> &str {
        self.windows.first().map_or("", |kept| &kept.app)
    }

    /// Those of its windows that are still there, the current one first.
    pub fn windows(&self, made_by: Makes<'_>) -> Vec<WindowHandle> {
        let there = |kept: &&Kept| match made_by(WindowHandle(kept.window)) {
            MadeBy::Gone => false,
            // Without a word of the system the app of the window decides.
            MadeBy::Unknown => true,
            now @ MadeBy::Process { .. } => kept.made.is_none_or(|made| Some(made) == process(now)),
        };
        let kept = self.windows.iter().filter(there);
        kept.map(|kept| WindowHandle(kept.window)).collect()
    }

    /// Whether `window` is of the app it was of when it was left.
    pub fn knows(&self, window: &Window) -> bool {
        let mut kept = self.windows.iter();
        kept.any(|kept| kept.window == window.handle.0 && kept.app == window.app)
    }
}

/// `name` as the files have it, or `invalid_args`. Some systems take capital
/// and small letters in the name of a file for the same.
fn checked(name: &str) -> Result<String, Error> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if !name.is_empty() && name.len() <= LONGEST && name.chars().all(plain) {
        return Ok(name.to_ascii_lowercase());
    }
    Err(Error::new(
        ErrorCode::InvalidArgs,
        format!(
            "the name of a session is 1 to {LONGEST} letters from a to z, digits, `-` and `_`, as \
             in `orders-2`"
        ),
    ))
}

/// The lock of the session `name`, and what it left.
fn paths(folder: &Path, name: &str) -> (PathBuf, PathBuf) {
    let file = |kind: &str| folder.join(format!("session-{name}.{kind}"));
    (file("lock"), file("json"))
}

fn read(folder: &Path, name: &str) -> Option<Left> {
    let text = patiently(|| fs::read(paths(folder, name).1)).ok()?;
    serde_json::from_slice(&text).ok()
}

/// At the door, by who holds the lock.
fn erase(folder: &Path, name: &str) -> Result<(), Error> {
    let (lock, left) = paths(folder, name);
    for path in [left, lock] {
        remove(&path).map_err(|error| failed("removing", &path, &error))?;
    }
    Ok(())
}

/// The name of this process's session, for as long as this lives. What it
/// left stays.
pub struct Name {
    name: String,
    files: Files,
    /// What the file says. None before the first `leaves`.
    left: Option<Left>,
    _lock: File,
}

impl Name {
    pub fn as_str(&self) -> &str {
        &self.name
    }

    /// Whether this is the name `asked`.
    pub fn is(&self, asked: &str) -> bool {
        self.name.eq_ignore_ascii_case(asked)
    }

    /// Notes what a later process would go on with.
    pub fn leaves(&mut self, left: Left) -> Result<(), Error> {
        if self.left.as_ref() == Some(&left) {
            return Ok(());
        }
        let path = paths(self.files.folder(), &self.name).1;
        let text = serde_json::json!(left).to_string();
        let written = self.files.write(&path, text.as_bytes(), a_moment());
        written.map_err(|error| failed("writing", &path, &error))?;
        self.left = Some(left);
        Ok(())
    }

    /// The session is over: nothing of it stays.
    pub fn ends(self) {
        // What cannot be removed goes with the next look, once its windows
        // are closed.
        if let Ok(_door) = door(&self.files) {
            _ = erase(self.files.folder(), &self.name);
        }
    }
}

/// A session with a name, as the list has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub name: String,
    /// The app of the window it was in last.
    pub app: String,
    /// Whether a living process has it.
    pub in_use: bool,
}

impl Seat {
    /// Takes `name` for this session, and gives what the last one of that name
    /// left, if any did. `refused` while a living process has it.
    pub fn takes_name(&self, name: &str) -> Result<(Name, Option<Left>), Error> {
        let name = checked(name)?;
        let files = self.0.held.files()?;
        let _door = door(files)?;
        let lock = locked(files, &paths(files.folder(), &name).0)?;
        let Some(lock) = lock else {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "another offhand has the session `{name}` right now; it is free once that one \
                     ends, and any other name is free now"
                ),
            ));
        };
        let left = read(files.folder(), &name);
        let name = Name {
            name,
            files: files.clone(),
            left: None,
            _lock: lock,
        };
        Ok((name, left))
    }

    /// Every session with a name, in the order of the names. One that no
    /// process has, and whose windows on `display` are all closed, is removed.
    pub fn names(&self, display: Option<u16>, made_by: Makes<'_>) -> Result<Vec<Session>, Error> {
        let files = self.0.held.files()?;
        let folder = files.folder();
        let _door = door(files)?;
        let all = entry::names(folder).map_err(|error| failed("reading", folder, &error))?;
        let name = |file: &String| {
            let name = file.strip_prefix("session-")?.strip_suffix(".lock")?;
            checked(name).ok().filter(|checked| checked == name)
        };
        let mut names: Vec<String> = all.iter().filter_map(name).collect();
        names.sort();
        let mut sessions = Vec::new();
        for name in names {
            let lock = locked(files, &paths(folder, &name).0);
            let in_use = !matches!(lock, Ok(Some(_)));
            let left = read(folder, &name);
            let of_here = left.as_ref().filter(|left| left.is_of(display));
            let closed = of_here.is_some_and(|left| left.windows(made_by).is_empty());
            if !in_use && (closed || left.is_none()) {
                // The lock goes after the files.
                _ = erase(folder, &name);
                continue;
            }
            let app = left.map_or_else(String::new, |left| left.app().to_owned());
            sessions.push(Session { name, app, in_use });
        }
        Ok(sessions)
    }
}
