//! Who is in the list, and a stop from outside.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::ErrorKind;
use std::path::Path;

use super::entry::{self, Entry, State};
use super::{failed, patiently};
use crate::error::{Error, ErrorCode};

/// Whether agent `number` lives. What a dead one left is removed.
fn lives(folder: &Path, number: u32) -> bool {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    let lock = match patiently(|| options.open(entry::lock_path(folder, number))) {
        Ok(lock) => lock,
        Err(error) => return error.kind() != ErrorKind::NotFound,
    };
    match lock.try_lock() {
        Ok(()) => {
            // Under its lock, so no new agent has the number meanwhile.
            // One that cannot be removed is still nobody's.
            _ = entry::clear(folder, number);
            false
        }
        // When it cannot be told, it is listed: it may be there to stop.
        Err(TryLockError::WouldBlock | TryLockError::Error(_)) => true,
    }
}

/// The living agents of the list `folder` holds, by their number. A folder
/// that is not there holds none. An agent that was asked to stop is
/// `stopped`, whether it has looked yet or not.
pub fn list(folder: &Path) -> Result<Vec<Entry>, Error> {
    let numbers = match entry::numbers(folder) {
        Ok(numbers) => numbers,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed("reading", folder, &error)),
    };
    let alive = numbers.into_iter().filter(|number| lives(folder, *number));
    let agents = alive.filter_map(|number| entry::read(folder, number));
    Ok(agents
        .map(|mut agent| {
            if agent.stop_asked(folder) {
                agent.state = State::Stopped;
            }
            agent
        })
        .collect())
}

/// Asks the living agent `number`, or with none every one, to stop, and
/// returns those it asked. Each looks for that wherever it looks at the
/// stop key, and once it has seen it, it runs no line again. A number no
/// living agent has is `invalid_args`.
pub fn stop(folder: &Path, number: Option<u32>) -> Result<Vec<Entry>, Error> {
    let mut agents = list(folder)?;
    if let Some(number) = number {
        agents.retain(|agent| agent.number == number);
        if agents.is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidArgs,
                format!("no agent has the number {number}; `offhand agents` lists those that run"),
            ));
        }
    }
    // Each is asked, also after one that cannot be.
    let mut failure = None;
    for agent in &agents {
        let path = agent.stop_path(folder);
        if let Err(error) = patiently(|| File::create(&path)) {
            failure = Some(failed("writing", &path, &error));
        }
    }
    failure.map_or(Ok(agents), Err)
}
