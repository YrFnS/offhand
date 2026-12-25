//! What an agent says of itself in the list, and the files that hold it.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Deserializer, Serialize};

use super::files::{Files, patiently, patiently_until, remove};
use crate::desktop::Desktops;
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
    /// Whether the agent holds the claim on it, which keeps every other off:
    /// two agents can have one window, and one of them works it. An older
    /// offhand does not say.
    #[serde(default)]
    pub claimed: bool,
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
    pub desktop: Desktops,
    /// The window it works on. None before it has one.
    pub window: Option<Named>,
    /// The others it has, on either desktop. An older offhand wrote the one
    /// of the second desktop alone, as `other_window`.
    #[serde(default, alias = "other_window", deserialize_with = "one_or_several")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_windows: Vec<Named>,
    pub state: State,
    /// When it started, in seconds since 1970 (UTC).
    pub started: u64,
}

fn one_or_several<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Named>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Windows {
        One(Named),
        Several(Vec<Named>),
    }
    Ok(match Windows::deserialize(from)? {
        Windows::One(window) => vec![window],
        Windows::Several(windows) => windows,
    })
}

/// The file that agent `number` holds locked while it lives.
pub(super) fn lock_path(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.lock"))
}

fn path(folder: &Path, number: u32) -> PathBuf {
    folder.join(format!("{number}.json"))
}

/// The file whose name tells who asks agent `number` to stop its `token`.
pub(super) fn token_path(folder: &Path, number: u32, token: u64) -> PathBuf {
    folder.join(format!("{number}.{token:x}.agent"))
}

/// The file whose being there asks that one session to stop.
pub(super) fn stop_path(folder: &Path, number: u32, token: u64) -> PathBuf {
    folder.join(format!("{number}.{token:x}.stop"))
}

/// The tokens the files of agent `number` name: one, unless some other
/// program put more there.
pub(super) fn tokens(folder: &Path, number: u32) -> io::Result<Vec<u64>> {
    let token = |name: &String| {
        let name = name.strip_prefix(&format!("{number}."))?;
        u64::from_str_radix(name.strip_suffix(".agent")?, 16).ok()
    };
    Ok(names(folder)?.iter().filter_map(token).collect())
}

impl Entry {
    /// Whether it was asked to stop.
    pub(super) fn stop_asked(&self, folder: &Path) -> bool {
        stop_path(folder, self.number, self.token).exists()
    }

    /// It as the file holds it, which is never more than is read of one:
    /// the last of its windows are left out when their titles are too long.
    fn text(&self) -> serde_json::Result<Vec<u8>> {
        let mut entry = self.clone();
        loop {
            let text = serde_json::to_vec(&entry)?;
            if text.len() as u64 <= BYTES || entry.other_windows.pop().is_none() {
                return Ok(text);
            }
        }
    }

    /// Writes it whole into a file beside, and swaps that in, trying until
    /// `until`. When that fails the old one stays as it was.
    pub(super) fn write(&self, files: &Files, until: Instant) -> io::Result<()> {
        let folder = files.folder();
        let new = folder.join(format!("{}.new", self.number));
        let written = (self.text())
            .map_err(io::Error::from)
            .and_then(|text| files.write(&new, &text, until))
            .and_then(|()| patiently_until(until, || fs::rename(&new, path(folder, self.number))));
        if written.is_err() {
            // It may hold a title. `clear` removes what stays here.
            _ = remove(&new);
        }
        written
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

/// The numbers that an agent has or had, lowest first. A lock is enough:
/// an agent whose entry is gone or broken is one all the same.
pub(super) fn numbers(folder: &Path) -> io::Result<BTreeSet<u32>> {
    let number = |name: &String| name.strip_suffix(".lock")?.parse().ok();
    Ok(names(folder)?.iter().filter_map(number).collect())
}

/// The names of the files in `folder`. One that is no text is none of the
/// list's.
pub(super) fn names(folder: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for file in fs::read_dir(folder)? {
        names.extend(file?.file_name().into_string().ok());
    }
    Ok(names)
}

/// Removes what earlier agents with this number left, but for the lock.
/// Only who holds that lock may: then all of it is of processes that ended.
pub(super) fn clear(folder: &Path, number: u32) -> io::Result<()> {
    let own = format!("{number}.");
    let left = |name: &String| {
        name.strip_prefix(&own).is_some_and(|kind| {
            matches!(kind, "json" | "new") || kind.ends_with(".stop") || kind.ends_with(".agent")
        })
    };
    let mut cleared = Ok(());
    for name in names(folder)?.iter().filter(|name| left(name)) {
        cleared = remove(&folder.join(name)).and(cleared);
    }
    cleared
}
