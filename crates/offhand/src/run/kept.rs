//! A program of the harness that goes on running from one turn to the next:
//! what is written to it and what it prints, a line at a time.
//!
//! It is started as every program of a harness is, and ended when this is let
//! go (see `Started`). Writing and reading go on beside the run, so a program
//! that reads nothing, or prints before it has read everything, holds up
//! nobody.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::{ModelError, STOP_LOOK};

use super::harness::{REPLY_BYTES_MOST, Started, halted, too_much, too_slow};

/// How many lines are read ahead of who asks for them.
const LINES_AHEAD: usize = 256;

#[derive(Debug)]
pub(super) struct Kept {
    // Let go first: the two threads below end with the program.
    _program: Started,
    write: Sender<String>,
    lines: Receiver<Vec<u8>>,
}

/// How long one reply is waited for, and how much of it was read.
pub(super) struct Asking<'a> {
    wait: Duration,
    late: Instant,
    read: usize,
    /// When `stopped` was last asked.
    looked: Instant,
    stopped: &'a mut dyn FnMut() -> bool,
}

impl<'a> Asking<'a> {
    pub fn new(wait: Duration, stopped: &'a mut dyn FnMut() -> bool) -> Self {
        Self {
            wait,
            late: Instant::now() + wait,
            read: 0,
            looked: Instant::now(),
            stopped,
        }
    }
}

impl Kept {
    pub fn new(command: Command) -> Result<Self, ModelError> {
        let mut program = Started::new(command)?;
        let (stdin, stdout) = program.pipes();
        let (write, written) = mpsc::channel::<String>();
        thread::spawn(move || {
            let Some(mut stdin) = stdin else { return };
            for text in written {
                // A program that ended reads no more, and prints no more.
                if stdin.write_all(text.as_bytes()).is_err() || stdin.flush().is_err() {
                    break;
                }
            }
        });
        let (send, lines) = mpsc::sync_channel(LINES_AHEAD);
        thread::spawn(move || {
            let Some(stdout) = stdout else { return };
            let mut stdout = BufReader::new(stdout);
            loop {
                let mut line = Vec::new();
                // One byte more than a reply may hold, so that a line too long
                // is known for it.
                let most = REPLY_BYTES_MOST as u64 + 1;
                match stdout.by_ref().take(most).read_until(b'\n', &mut line) {
                    Ok(1..) if send.send(line).is_ok() => {}
                    Ok(_) | Err(_) => break,
                }
            }
        });
        Ok(Self {
            _program: program,
            write,
            lines,
        })
    }

    /// Writes `text`, some time from now. One that cannot be written shows as
    /// a program that prints no more.
    pub fn say(&self, text: String) {
        _ = self.write.send(text);
    }

    /// The lines it printed since it was last asked for one. None when it has
    /// ended.
    pub fn unasked(&self) -> Option<Vec<Vec<u8>>> {
        let mut lines = Vec::new();
        loop {
            match self.lines.try_recv() {
                Ok(line) => lines.push(line),
                Err(TryRecvError::Empty) => return Some(lines),
                Err(TryRecvError::Disconnected) => return None,
            }
        }
    }

    /// Whether it still runs, and none of those lines is such that `closes`
    /// says it closed a turn.
    pub fn waits(&self, closes: impl Fn(&[u8]) -> bool) -> bool {
        let lines = self.unasked();
        lines.is_some_and(|lines| !lines.iter().any(|line| closes(line)))
    }

    /// The next line it prints. The errors are those of `Started::ask`, and
    /// after one of them this is to be let go.
    pub fn line(&self, asking: &mut Asking<'_>) -> Result<Vec<u8>, ModelError> {
        loop {
            // Also between lines that are there already: a program that never
            // rests would be read past its time, and past the person's stop.
            if asking.looked.elapsed() >= STOP_LOOK {
                asking.looked = Instant::now();
                if (asking.stopped)() {
                    return Err(halted());
                }
            }
            let left = asking.late.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(too_slow(asking.wait));
            }
            match self.lines.recv_timeout(left.min(STOP_LOOK)) {
                Ok(line) => {
                    asking.read += line.len();
                    if asking.read > REPLY_BYTES_MOST {
                        return Err(too_much());
                    }
                    return Ok(line);
                }
                Err(_) if (asking.stopped)() => return Err(halted()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(ModelError::Transient(
                        "the harness ended before it had replied. offhand reads none of what it \
                         says of its errors: run the harness by hand to see them"
                            .to_owned(),
                    ));
                }
            }
        }
    }
}
