//! What an agent says of itself in the list, and the files that hold it.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{patiently, remove};
use crate::desktop::Desktop;
use crate::modes::Mode;

/// The most of an entry's file that is read. A whole one is shorter.
const BYTES: u64 = 16 * 1024;

/// What an agent is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// It waits for its next batch.
    Ready,
    /// A batch of its lines runs.
    Working,
    /// It runs nothing until it is told to go on: the person's own mouse or
    /// keyboard paused it, or it stopped itself with the tool `stop`.
    Paused,
    /// The person stopped it, for good: with the stop key, or from outside,
    /// which counts from the moment it was asked for.
    Stopped,
}

impl State {
    /// The state as the output writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Working => "working",
            Self::Paused => "paused",
            Self::Stopped => "stopped",
        }
    }
}

/// A window by the names a person knows it by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub app: String,
    pub title: String,
}

/// One agent of the list. It holds no task, no typed text and no command:
/// the title of its window is the most private thing in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The lowest number that was free when it started; the first is 1.
    pub number: u32,
    /// The id of its process.
    pub process: u32,
    /// A random number of this one session, which tells it from an earlier
    /// agent with the same number.
    pub(super) token: u64,
    /// The program that drives it, as that program names itself.
    pub client: String,
    pub mode: Mode,
    pub desktop: Desktop,
    /// The window it is bound to. None before it has one.
    pub window: Option<Named>,
    pub state: State,
    /// When it started, in seconds since 1970 (UTC).
    pub started: u64,
}

/// The file that agent `number` holds locked while it lives.
pub(super) fn lock_path(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.lock"))
}

fn path(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.json"))
}

impl Entry {
    /// The file whose being there asks this session to stop.
    pub(super) fn stop_path(&self, folder: &Path) -> PathBuf {
        folder.join(format!("{}.{:x}.stop", self.number, self.token))
    }

    /// Whether it was asked to stop.
    pub(super) fn stop_asked(&self, folder: &Path) -> bool {
        self.stop_path(folder).exists()
    }

    /// Writes it whole into a file beside, and swaps that in. When that
    /// fails the old one is removed, so that the list says nothing of this
    /// agent rather than something that is no longer so. True when it is
    /// in the list; an error when the old one is still there.
    pub(super) fn write(&self, folder: &Path) -> io::Result<bool> {
        let (new, path) = (
            folder.join(format!("{}.new", self.number)),
            path(folder, self.number),
        );
        let written = serde_json::to_vec(self)
            .map_err(io::Error::from)
            .and_then(|text| patiently(|| fs::write(&new, &text)))
            .and_then(|()| patiently(|| fs::rename(&new, &path)));
        match written {
            Ok(()) => Ok(true),
            Err(_) => remove(&path).map(|()| false),
        }
    }
}

/// What agent `number` last said of itself. None when nothing is there, or
/// nothing that can be read. It says nothing of whether the agent lives.
pub(super) fn read(folder: &Path, number: u32) -> Option<Entry> {
    let text = patiently(|| {
        let mut text = Vec::new();
        let file = fs::File::open(path(folder, number))?;
        file.take(BYTES).read_to_end(&mut text).map(|_| text)
    });
    let entry: Entry = serde_json::from_slice(&text.ok()?).ok()?;
    (entry.number == number).then_some(entry)
}

/// The numbers the list has an entry for, of the living and the dead,
/// lowest first.
pub(super) fn numbers(folder: &Path) -> io::Result<Vec<u32>> {
    let mut numbers: Vec<u32> = names(folder)?
        .iter()
        .filter_map(|name| name.strip_suffix(".json")?.parse().ok())
        .collect();
    numbers.sort_unstable();
    Ok(numbers)
}

/// The names of the files in `folder`.
pub(super) fn names(folder: &Path) -> io::Result<Vec<String>> {
    let files = fs::read_dir(folder)?.flatten();
    Ok(files
        .filter_map(|file| file.file_name().into_string().ok())
        .collect())
}

/// Removes what earlier agents with this number left. Only who holds the
/// number's lock may: then all of it is of processes that ended.
pub(super) fn clear(folder: &Path, number: u32) -> io::Result<()> {
    remove(&path(folder, number))?;
    let own = format!("{number}.");
    for name in names(folder)? {
        if name.starts_with(&own) && name.ends_with(".stop") {
            remove(&folder.join(name))?;
        }
    }
    Ok(())
}
