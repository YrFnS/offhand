//! The task this window started: one `offhand run`, the end of what it
//! prints, and how it is stopped.

use std::io::Read;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::agents::plain;
use crate::offhand::{Failure, Offhand, Stop};

/// Bytes kept of the end of what a task prints: its last line, or its error.
const KEPT: usize = 16 * 1024;

/// Characters shown of how a task ended.
const LONGEST_END: usize = 600;

/// How long a task is left alone between two looks for its end.
const LOOK: Duration = Duration::from_millis(50);

pub struct Run {
    program: Mutex<Child>,
    /// The id of its process, which the list of agents names it by.
    process: u32,
    /// What it prints and what it says of its errors, each once it has ended.
    printed: Mutex<Option<[Receiver<Vec<u8>>; 2]>>,
    /// Whether a Stop of it is under way.
    pub stopping: AtomicBool,
    ended_here: AtomicBool,
}

/// How a task ended. `said` is safe to show.
#[derive(Debug, PartialEq)]
pub struct End {
    /// Its exit code, or what the system says in the place of one.
    pub code: String,
    /// The last line it printed, and what it said of its errors.
    pub said: String,
}

/// What came of stopping a task.
#[derive(Debug, PartialEq)]
pub enum Halt {
    /// It was in the list of agents, and offhand stopped it.
    Stopped,
    /// It was not in the list, so it held no key and no button, and its
    /// program was ended by the handle it was started with.
    Ended,
    /// It had ended by itself.
    Over,
    /// offhand has it in the list no longer, and its program still runs.
    Gone,
    /// It is not in the list, which offhand warns may not be the whole one,
    /// so its program was not ended. The warning is safe to show.
    Unsure(String),
    /// offhand answered, and does not name it as stopped.
    LeftRunning,
    /// An agent of the list cannot be read and may be this task, so its
    /// program was not ended.
    Unread,
    /// Its program was not ended, and this is why. Safe to show.
    NotEnded(String),
    /// `offhand stop` ran, and whether it stopped the task is not known.
    InDoubt(Failure),
    /// It was not stopped.
    Failed(Failure),
}

impl Run {
    /// Starts `offhand run` on `task` (see `Offhand::run`).
    pub fn start(offhand: &Offhand, mode: &str, app: &str, task: &str) -> Result<Self, Failure> {
        let mut program = offhand.run(mode, app, task)?;
        let printed = [last(program.stdout.take()), last(program.stderr.take())];
        Ok(Self {
            process: program.id(),
            program: Mutex::new(program),
            printed: Mutex::new(Some(printed)),
            stopping: AtomicBool::new(false),
            ended_here: AtomicBool::new(false),
        })
    }

    fn program(&self) -> MutexGuard<'_, Child> {
        // A thread that panicked leaves the program as it was.
        self.program.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether this window ended its program, which then says nothing of
    /// how the task went.
    pub fn ended_here(&self) -> bool {
        self.ended_here.load(SeqCst)
    }

    /// Waits for the task to end and says how it did.
    pub fn end(&self) -> End {
        let code = loop {
            // Let go between two looks, so that a Stop gets to the program.
            let looked = self.program().try_wait();
            match looked {
                Ok(None) => thread::sleep(LOOK),
                Ok(Some(status)) => {
                    let code = status.code();
                    break code.map_or_else(|| status.to_string(), |code| code.to_string());
                }
                Err(error) => break error.to_string(),
            }
        };
        let printed = self.printed.lock().map(|mut printed| printed.take());
        let [out, errors] = printed
            .ok()
            .flatten()
            .map_or_else(Default::default, |pipes| {
                // shortcut: as `text_of` in `offhand`, a program that the task
                // left running with its pipe is waited for no longer than this.
                pipes.map(|pipe| {
                    pipe.recv_timeout(Duration::from_secs(1))
                        .unwrap_or_default()
                })
            });
        let out = String::from_utf8_lossy(&out);
        let line = out.lines().rev().find(|line| !line.trim().is_empty());
        let said = format!(
            "{} {}",
            line.unwrap_or_default(),
            String::from_utf8_lossy(&errors)
        );
        // The end of it: what offhand said last is why the task ended.
        let said = plain(&said, usize::MAX);
        let kept = said.char_indices().rev().nth(LONGEST_END - 1);
        let cut = kept.map_or(0, |(at, _)| at);
        let mark = if cut > 0 { "…" } else { "" };
        End {
            code,
            said: format!("{mark}{}", said[cut..].trim_start()),
        }
    }

    /// Whether its program has ended.
    fn over(&self) -> bool {
        matches!(self.program().try_wait(), Ok(Some(_)))
    }

    /// What is known of a task that is in the list no longer.
    fn left(&self) -> Halt {
        if self.over() { Halt::Over } else { Halt::Gone }
    }

    /// Stops the task. One that is in the list of agents is stopped by
    /// offhand and by nothing else: it may hold a key or a button down, which
    /// only offhand lets go of. One that is not in the list, as a dry run
    /// never is, acts on nothing, and its program is ended.
    pub fn halt(&self, offhand: &Offhand) -> Halt {
        // Before the list is read: the id of a process that has ended can be
        // given to another one, which is not this task.
        if self.over() {
            return Halt::Over;
        }
        let found = match offhand.list() {
            Ok(found) => found,
            Err(failure) => return Halt::Failed(failure),
        };
        let own = |process: &Option<u32>| *process == Some(self.process);
        if let Some(agent) = found.agents.iter().find(|agent| own(&agent.process)) {
            return match offhand.stop(&agent.number.to_string(), agent.id()) {
                Ok(Stop::Stopped) => Halt::Stopped,
                // It left the list by itself, which it does as it ends.
                Ok(Stop::Ended | Stop::Another) => self.left(),
                Ok(Stop::LeftRunning) => Halt::LeftRunning,
                Ok(Stop::InDoubt(failure)) => Halt::InDoubt(failure),
                Err(failure) => Halt::Failed(failure),
            };
        }
        // Not in this list is not in the list, only when this is all of it.
        if let Some(warning) = found.warning {
            return Halt::Unsure(plain(&warning, LONGEST_END));
        }
        if found.agents.iter().any(|agent| agent.process.is_none()) {
            return Halt::Unread;
        }
        let mut program = self.program();
        if matches!(program.try_wait(), Ok(Some(_))) {
            return Halt::Over;
        }
        match program.kill() {
            Ok(()) => {
                self.ended_here.store(true, SeqCst);
                Halt::Ended
            }
            Err(error) => Halt::NotEnded(plain(&error.to_string(), LONGEST_END)),
        }
    }
}

/// Reads `pipe` to its end on a thread of its own, so that a task never
/// waits for its reader, and keeps the last `KEPT` bytes of it.
fn last(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let (mut kept, mut part) = (Vec::new(), [0; 4096]);
        if let Some(mut pipe) = pipe {
            while let Ok(read @ 1..) = pipe.read(&mut part) {
                kept.extend_from_slice(&part[..read]);
                if kept.len() > 2 * KEPT {
                    kept.drain(..kept.len() - KEPT);
                }
            }
        }
        _ = send.send(kept);
    });
    receive
}

#[cfg(test)]
#[path = "run_tests.rs"]
pub mod tests;
