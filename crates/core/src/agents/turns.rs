//! The stop key, which the agents of the list press by turns.
//!
//! Each offhand process watches the key for itself, and what it sees does not
//! tell another agent's press from the person's. So no agent is told to leave
//! a press out: whoever could say "that one was mine" could hide a press of
//! the person's. In place of that the agents together never press the key as
//! often, in as short a time, as a stop takes. While another agent lives, one
//! that is about to press the key looks here when the others last did, and
//! waits. A stop is then the person's, as it was.
//!
//! `stop-key.json` holds the moments of the latest such presses, in
//! milliseconds since 1970. It is read and written at the `door`.

use std::fs;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::claim::door;
use super::files::{Files, a_moment, failed, patiently};
use super::list::others_live;
use super::seat::Seat;
use crate::error::Error;

/// The most moments kept. `safety.stop_presses` may be no more.
const KEPT: usize = 16;

/// Now, on the one clock that processes share.
fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0))
}

/// The moments of the file, oldest first. One that cannot be read holds
/// none. A clock that was set back leaves moments to come: they count as now.
fn moments(files: &Files, now: u64) -> Vec<u64> {
    let read = patiently(|| fs::read(files.folder().join("stop-key.json")));
    let read = read
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok());
    let mut moments: Vec<u64> = read.unwrap_or_default();
    for moment in &mut moments {
        *moment = now.min(*moment);
    }
    moments.sort_unstable();
    moments
}

fn write(files: &Files, moments: &[u64]) -> Result<(), Error> {
    let latest = &moments[moments.len().saturating_sub(KEPT)..];
    let path = files.folder().join("stop-key.json");
    let text = serde_json::json!(latest).to_string();
    let written = files.write(&path, text.as_bytes(), a_moment());
    written.map_err(|error| failed("writing", &path, &error))
}

/// What an agent that wants to press the stop key is told.
#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    /// No other agent lives, so nobody is to be spared.
    Alone,
    /// It may press the key now, and the press is noted under this moment.
    Now(u64),
    /// It has to ask again after this time.
    Later(Duration),
    /// One press is a stop, so none is spared.
    Never,
}

impl Seat {
    /// Whether this agent may press the stop key now, when all agents
    /// together are to press it no more than `most` times `within` any time
    /// of that length. An error when the list cannot tell.
    pub fn turn(&self, most: usize, within: Duration) -> Result<Turn, Error> {
        let files = self.0.held.files()?;
        if !others_live(files, self.listed()?)? {
            return Ok(Turn::Alone);
        }
        if most == 0 {
            return Ok(Turn::Never);
        }
        let _door = door(files)?;
        let now = now();
        let mut pressed = moments(files, now);
        // The press after which there would be one too many.
        let before = pressed
            .len()
            .checked_sub(most)
            .and_then(|at| pressed.get(at));
        let since = before.map(|before| Duration::from_millis(now - before));
        if let Some(left) = since.and_then(|since| within.checked_sub(since)) {
            // Written back, so that a moment to come does not stay one.
            write(files, &pressed)?;
            // A millisecond more: the moments are whole ones.
            return Ok(Turn::Later(left + Duration::from_millis(1)));
        }
        pressed.push(now);
        write(files, &pressed)?;
        Ok(Turn::Now(now))
    }

    /// The press noted under `noted` was made just now: from here on the
    /// others wait.
    pub fn turned(&self, noted: u64) {
        let Ok(files) = self.0.held.files() else {
            return;
        };
        // Without the door the note stands as it is, from before the press.
        let Ok(_door) = door(files) else { return };
        let now = now();
        let mut pressed = moments(files, now);
        if let Some(at) = pressed.iter().rposition(|moment| *moment == noted) {
            pressed[at] = now;
            pressed.sort_unstable();
            _ = write(files, &pressed);
        }
    }
}
