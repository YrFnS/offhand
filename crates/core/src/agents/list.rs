//! Who is in the list, and a stop from outside.

use std::fs::{OpenOptions, TryLockError};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::entry::{self, Entry, State};
use super::files::{Files, PAUSE, a_moment, failed, patiently};
use crate::error::{Error, ErrorCode};

/// How long an agent with a number and no entry is looked at again: one
/// that joins has its number a few milliseconds before its entry.
const JOINING: Duration = Duration::from_millis(200);

/// A living agent, as the list has it.
#[derive(Debug, Clone)]
pub struct Agent {
    pub number: u32,
    /// `Stopped` from the moment a stop was asked for, whether the agent
    /// has looked yet or not. None when nothing is known of it.
    pub state: Option<State>,
    /// What it says of itself, but for its state. None when its process
    /// holds the number and nothing more of it can be read.
    pub says: Option<Entry>,
    /// The token of its session, from its entry or else from the one file
    /// named for it.
    token: Option<u64>,
}

/// Whether agent `number` lives. What a dead one left is removed.
fn lives(folder: &Path, number: u32) -> bool {
    let path = entry::lock_path(folder, number);
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    let lock = match patiently(|| options.open(&path)) {
        Ok(lock) => lock,
        // A directory is nobody's lock.
        Err(error) => return error.kind() != ErrorKind::NotFound && !path.is_dir(),
    };
    // Shared, so that two who look at once do not take each other for the
    // agent, whose own lock lets nobody in.
    match lock.try_lock_shared() {
        Ok(()) => {
            // No new agent has the number while this is held. What cannot
            // be removed is still nobody's.
            _ = entry::clear(folder, number);
            false
        }
        // When it cannot be told, it is listed: it may be there to stop.
        Err(TryLockError::WouldBlock | TryLockError::Error(_)) => true,
    }
}

/// Agent `number`, if it lives. One that says nothing of itself is looked
/// at again until `until`.
fn look(folder: &Path, number: u32, until: Instant) -> Option<Agent> {
    while lives(folder, number) {
        let says = entry::read(folder, number);
        if says.is_some() || Instant::now() >= until {
            let state = says.as_ref().map(|says| {
                if says.stop_asked(folder) {
                    State::Stopped
                } else {
                    says.state
                }
            });
            let named = || match entry::tokens(folder, number).ok()?.as_slice() {
                [token] => Some(*token),
                _ => None,
            };
            let token = says.as_ref().map(|says| says.token).or_else(named);
            return Some(Agent {
                number,
                state,
                says,
                token,
            });
        }
        sleep(PAUSE);
    }
    None
}

/// Whether an agent with another number than `mine` lives.
pub(super) fn others_live(files: &Files, mine: u32) -> Result<bool, Error> {
    let folder = files.folder();
    let numbers = entry::numbers(folder).map_err(|error| failed("reading", folder, &error))?;
    let other = |number: &u32| *number != mine && lives(folder, *number);
    Ok(numbers.iter().any(other))
}

/// The living agents of the list, by their number, also one of which
/// nothing but its number is known. A folder that is not there holds none.
pub fn list(files: &Files) -> Result<Vec<Agent>, Error> {
    let folder = files.folder();
    let numbers = match entry::numbers(folder) {
        Ok(numbers) => numbers,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed("reading", folder, &error)),
    };
    let until = Instant::now() + JOINING;
    let agents = numbers.into_iter();
    Ok(agents
        .filter_map(|number| look(folder, number, until))
        .collect())
}

impl Agent {
    /// Tells this session from every other that had or gets its number, for
    /// `stop_one`. None when its files name no one session.
    pub fn id(&self) -> Option<String> {
        self.token.map(|token| format!("{token:x}"))
    }

    /// Asks it to stop, by the token its entry holds and by the name of
    /// the file that holds nothing else, which is there also when the entry
    /// cannot be read.
    fn ask(&self, files: &Files) -> Result<(), String> {
        let said = |error: io::Error| error.to_string();
        let mut tokens = entry::tokens(files.folder(), self.number).map_err(said)?;
        tokens.extend(self.says.as_ref().map(|says| says.token));
        if tokens.is_empty() {
            return Err("nothing is known of it but its number".to_owned());
        }
        for token in tokens {
            let path = entry::stop_path(files.folder(), self.number, token);
            files.write(&path, b"", a_moment()).map_err(said)?;
        }
        Ok(())
    }
}

/// Asks the living agent `number`, or with none every one, to stop, and
/// returns those it asked. Each looks for that wherever it looks at the
/// stop key, and once it has seen it, it runs no line again. A number no
/// living agent has is `invalid_args`. When one cannot be asked, the others
/// are all the same, and the error says which is which.
pub fn stop(files: &Files, number: Option<u32>) -> Result<Vec<Agent>, Error> {
    let mut agents = list(files)?;
    if let Some(number) = number {
        agents.retain(|agent| agent.number == number);
        if agents.is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidArgs,
                format!("no agent has the number {number}; `offhand agents` lists those that run"),
            ));
        }
    }
    let (mut asked, mut missed) = (Vec::new(), Vec::new());
    for agent in agents {
        match agent.ask(files) {
            Ok(()) => asked.push(agent),
            Err(why) => missed.push(format!("agent {} ({why})", agent.number)),
        }
    }
    if missed.is_empty() {
        return Ok(asked);
    }
    let asked: Vec<String> = asked.iter().map(|agent| agent.number.to_string()).collect();
    let others = if asked.is_empty() {
        String::new()
    } else {
        format!(". Stopped: {}", asked.join(", "))
    };
    Err(Error::new(
        ErrorCode::Io,
        format!(
            "not stopped: {}. The stop key still stops it{others}",
            missed.join(", ")
        ),
    ))
}

/// Asks the agent `number` to stop only if it still is the session `id`. The
/// file written names that session, so a later agent with the number is not
/// stopped by it, also when the number passes on during this call.
pub fn stop_one(files: &Files, number: u32, id: &str) -> Result<Vec<Agent>, Error> {
    let found = list(files)?
        .into_iter()
        .find(|agent| agent.number == number && agent.id().as_deref() == Some(id));
    let Some((agent, token)) = found.and_then(|agent| agent.token.map(|token| (agent, token)))
    else {
        return Err(Error::new(
            ErrorCode::InvalidArgs,
            format!(
                "no agent has the number {number} and the id given; `offhand agents` lists both"
            ),
        ));
    };
    let path = entry::stop_path(files.folder(), number, token);
    files.write(&path, b"", a_moment()).map_err(|error| {
        let why = format!("not stopped: agent {number} ({error}). The stop key still stops it");
        Error::new(ErrorCode::Io, why)
    })?;
    Ok(vec![agent])
}
