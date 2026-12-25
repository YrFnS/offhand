//! What the person types into the terminal of a run: each line is a new task
//! (see core's `Task::typed`).
//!
//! Only a terminal is read. A program that starts offhand with a pipe as its
//! standard input, or a script that has a file there, gets none of it eaten.
//! And only one offhand is in the foreground of: a system that knows jobs
//! stops a program that reads the terminal in the background. The reading
//! goes on beside the run and ends with the process.

use std::io::{BufRead, IsTerminal as _, stdin};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

/// The lines that were typed and not yet asked for. None: nobody can type.
pub struct Typed(Option<Receiver<String>>);

impl Typed {
    /// The lines of the terminal this process has as its standard input.
    pub fn at_the_terminal() -> Self {
        if stdin().is_terminal() && in_front() {
            Self::from(|| stdin().lock())
        } else {
            Self(None)
        }
    }

    #[cfg(test)]
    pub const fn nothing() -> Self {
        Self(None)
    }

    /// The lines of what `open` gives, read on a thread of its own.
    pub(super) fn from<R: BufRead>(open: impl FnOnce() -> R + Send + 'static) -> Self {
        let (send, typed) = channel();
        thread::spawn(move || {
            for line in open().lines() {
                // A line that is no text, or a terminal that is gone, ends it.
                let Ok(line) = line else { break };
                let line = line.trim();
                if !line.is_empty() && send.send(line.to_owned()).is_err() {
                    break;
                }
            }
        });
        Self(Some(typed))
    }

    pub(super) const fn listens(&self) -> bool {
        self.0.is_some()
    }

    /// The last line typed since this was asked before. The ones before it
    /// were replaced by it.
    pub(super) fn last(&self) -> Option<String> {
        self.0.as_ref()?.try_iter().last()
    }
}

/// Whether this process may read its terminal: it is in the foreground there.
/// Linux says so in the list of what it knows of the process.
#[cfg(target_os = "linux")]
fn in_front() -> bool {
    std::fs::read_to_string("/proc/self/stat").is_ok_and(|stat| foreground(&stat))
}

/// Windows has no jobs of a terminal.
#[cfg(windows)]
const fn in_front() -> bool {
    true
}

/// Elsewhere nothing says it without an `unsafe` call, so nothing is read.
#[cfg(not(any(windows, target_os = "linux")))]
const fn in_front() -> bool {
    false
}

/// Whether the process group in `stat`, the text of `/proc/<pid>/stat`, is the
/// one in the foreground of its terminal. The name of the program is in
/// brackets, and may hold any character; after it come its state, its parent,
/// its group, its session, its terminal and that terminal's foreground group.
#[cfg(any(test, target_os = "linux"))]
pub(super) fn foreground(stat: &str) -> bool {
    let after = stat.rsplit_once(')').map_or("", |(_, after)| after);
    let fields: Vec<&str> = after.split_whitespace().collect();
    matches!((fields.get(2), fields.get(5)), (Some(own), Some(front)) if own == front)
}
