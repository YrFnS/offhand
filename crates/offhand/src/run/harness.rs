//! The person's own CLI harness as the model of `offhand run`: each reply
//! is one run of the harness's program, which is given offhand's rules as
//! its system prompt and the turn on its standard input, and prints its
//! reply. With `harness.standby` on, the program for the next reply is
//! started ahead of its turn, for a harness that can wait for one (see
//! `standby`), and with `harness.session` on one program answers every turn of
//! a run, for a harness that can (see `session`). A harness that speaks the
//! Agent Client Protocol is always asked so (see `acp`). Each harness has a module that says what its program is
//! started with and how its reply is read (`claude`, `codex`), and a line
//! in `Harness::new`.
//!
//! The program is started with no shell, by the whole path it has in a
//! folder of `PATH`, and with none of the harness's own tools, MCP servers
//! or settings files, so all it does is answer with text. What it prints
//! is a model's reply like any other: the loop reads it, and every line of
//! it goes through the session and the gate. The task and the text of the
//! screen go to it on standard input and never as an argument, which other
//! programs on the machine can read; the rules and the person's notes from
//! the config file are an argument. What it writes to standard error is
//! thrown away unread, and nothing of either is logged.

use std::env;
use std::ffi::OsStr;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, STOP_LOOK, Turn};
use offhand_core::config::{self, HarnessName};

use super::acp::{Acp, Speaks, speaks};
use super::session::Session;
use super::standby::{self, Standby};
use super::{claude, codex};

/// The most bytes one reply may hold: far more than the lines of a batch
/// take, and little enough to hold in memory. A program that prints more
/// is ended.
pub(super) const REPLY_BYTES_MOST: usize = 1 << 20;

/// How long `ask` waits between two looks at a program that has printed
/// its reply and not ended yet.
const PAUSE: Duration = Duration::from_millis(5);

/// The code of the error Windows gives for a program whose command line
/// is too long to start it with (`ERROR_FILENAME_EXCED_RANGE`).
const LINE_TOO_LONG: i32 = 206;

/// What starts a harness's program: the program at a path, asked for a
/// model, with the rules.
pub(super) type Start = fn(&Path, &str, &str) -> Command;

/// What asks a harness for one reply: the program at a path, a model and
/// the rules as `Start` takes them, then the turn, the longest the reply
/// may take, and what says that the person has stopped the session.
pub(super) type Reply =
    fn(&Path, &str, &str, &str, Duration, &mut dyn FnMut() -> bool) -> Result<String, ModelError>;

/// A harness that is asked for each reply of a run.
#[derive(Debug)]
pub struct Harness {
    /// The harness's program, or why there is none to start.
    program: Result<PathBuf, String>,
    /// The model it is asked for. Empty: its own choice.
    model: String,
    /// The longest one reply may take.
    wait: Duration,
    way: Way,
}

/// How the program of a harness is asked for the replies of a run.
#[derive(Debug)]
enum Way {
    /// One is started for each reply when it is asked for, and read by this:
    /// with `harness.standby` off, and for a harness that cannot wait for its
    /// turn.
    Each(Reply),
    /// One is started for each reply, by this, ahead of its turn.
    Ahead(Standby, Start),
    /// One, started by this, gives every reply of the run.
    One(Session, Start),
    /// One gives them all, asked over the Agent Client Protocol.
    Acp(Acp, Speaks),
}

impl Harness {
    /// The model that asks the harness `settings` names, whose program is
    /// looked for in the folders of `path`, the value of `PATH`. None when
    /// they name no harness: nothing, or an endpoint, which has no program
    /// (see `own_key`). A harness that is not installed is one all
    /// the same: its first reply says what is missing.
    pub fn new(settings: &config::Harness, path: Option<&OsStr>) -> Option<Self> {
        if let Some(speaks) = speaks(settings.name) {
            return Some(Self {
                program: find(speaks.program, path),
                model: settings.model.clone(),
                wait: Duration::from_millis(settings.reply_millis.into()),
                way: Way::Acp(Acp::default(), speaks),
            });
        }
        // Each other harness: the name of its program, what asks it for one
        // reply, and what starts it ahead of its turn if it can wait.
        let (name, reply, ahead): (_, Reply, Option<Start>) = match settings.name {
            HarnessName::None
            | HarnessName::OpenaiCompatible
            | HarnessName::Anthropic
            | HarnessName::Opencode
            | HarnessName::Vendor => {
                return None;
            }
            HarnessName::Claude => ("claude", claude::reply, Some(standby::claude)),
            HarnessName::Codex => ("codex", codex::reply, None),
        };
        let way = match ahead {
            Some(start) if settings.session => Way::One(Session::default(), start),
            Some(start) if settings.standby => Way::Ahead(Standby::default(), start),
            Some(_) | None => Way::Each(reply),
        };
        Some(Self {
            program: find(name, path),
            model: settings.model.clone(),
            wait: Duration::from_millis(settings.reply_millis.into()),
            way,
        })
    }
}

impl Model for Harness {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let program = self.program.as_ref();
        let program = program.map_err(|why| ModelError::Final(why.clone()))?;
        let (model, rules, said) = (self.model.as_str(), turn.instructions, turn.message());
        match &mut self.way {
            Way::Each(reply) => reply(program, model, rules, &said, self.wait, stopped),
            Way::Ahead(standby, start) => {
                let start = || start(program, model, rules);
                standby.reply(&start, rules, &said, self.wait, stopped)
            }
            Way::Acp(acp, speaks) => {
                let start = |folder: &Path| speaks.command(program, model, folder);
                acp.reply(&start, rules, &said, self.wait, stopped)
            }
            Way::One(session, start) => {
                let start = || start(program, model, rules);
                session.reply(&start, rules, &said, self.wait, stopped)
            }
        }
    }
}

/// The whole path of the program `name`, in the first folder of `path`
/// that holds it. A folder that is not written whole is passed over, since
/// which folder it names depends on where offhand was started.
///
/// On Windows the program is `name.exe` and nothing else: a `.cmd` or
/// `.bat` file of that name is a script the system starts through its
/// shell, which reads the arguments again by rules of its own, so the
/// rules offhand sends could not be passed to it safely.
pub(super) fn find(name: &str, path: Option<&OsStr>) -> Result<PathBuf, String> {
    let folders: Vec<PathBuf> = path
        .map(|path| env::split_paths(path).collect())
        .unwrap_or_default();
    let held = |file: &str| {
        let whole = folders.iter().filter(|folder| folder.is_absolute());
        whole
            .map(|folder| folder.join(file))
            .find(|at| at.is_file())
    };
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    if let Some(program) = held(&file) {
        return Ok(program);
    }
    let script = cfg!(windows)
        && [".cmd", ".bat"]
            .iter()
            .any(|end| held(&format!("{name}{end}")).is_some());
    Err(if script {
        format!(
            "the harness `{name}` (harness.name) is on PATH as a .cmd or .bat script only, and \
             offhand starts no script: arguments cannot be passed to one safely. Install the \
             harness as a program, `{file}`"
        )
    } else {
        format!(
            "the harness `{name}` (harness.name) is not installed: no folder of PATH holds \
             `{file}`"
        )
    })
}

/// Why there is no reply of a harness that took longer than `wait`.
pub(super) fn too_slow(wait: Duration) -> ModelError {
    let wait = wait.as_millis();
    ModelError::Transient(format!(
        "the harness gave no reply in {wait} ms (harness.reply_millis), and was ended"
    ))
}

/// Why there is none of one that was asked as the person stopped the run.
pub(super) fn halted() -> ModelError {
    let said = "the person stopped the session while the harness was asked, and it was ended";
    ModelError::Final(said.to_owned())
}

/// Why none is taken of one that prints without end.
pub(super) fn too_much() -> ModelError {
    ModelError::Final(format!(
        "the harness printed more than the {REPLY_BYTES_MOST} bytes a reply may hold, and was \
         ended"
    ))
}

/// One reply of the program `command` starts now (see `Started::ask`).
pub(super) fn ask(
    command: Command,
    said: &str,
    wait: Duration,
    stopped: &mut dyn FnMut() -> bool,
) -> Result<String, ModelError> {
    Started::new(command)?.ask(said, |_| false, wait, stopped)
}

/// A program of the harness that this process started. It is ended by the
/// handle it was started with, and waited for, when this is let go: asked
/// or not, and however the asking ended.
#[derive(Debug)]
pub(super) struct Started(Child);

impl Started {
    /// Starts `command` with its standard input and output held by this
    /// process, and what it writes to standard error thrown away.
    pub(super) fn new(mut command: Command) -> Result<Self, ModelError> {
        let piped = command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let started = piped.stderr(Stdio::null()).spawn();
        started.map(Self).map_err(|error| {
            // What Windows answers to a command line longer than it takes.
            let long = cfg!(windows) && error.raw_os_error() == Some(LINE_TOO_LONG);
            ModelError::Final(if long {
                "the harness did not start: the line it is started with is longer than the \
                 32,767 characters Windows gives a program. The line holds offhand's rules and \
                 the notes of the config file (run.instructions, run.app_notes): shorten the \
                 notes"
                    .to_owned()
            } else {
                format!("the harness did not start: {error}")
            })
        })
    }

    /// The program's one reply: `said` goes to its standard input, which
    /// is then closed, and what it has printed when it ends is the reply,
    /// without the blank at either end. `closes` is asked of each line it
    /// prints whether the reply is whole with that line: at a yes the
    /// program is read and waited for no further, and what it printed up
    /// to there is the reply, whatever its exit code would have been.
    ///
    /// A program that has not ended `wait` after it was asked, or that
    /// prints more than `REPLY_BYTES_MOST`, is ended before this returns,
    /// as every program is (see `Started`). So is one that is still
    /// awaited when `stopped`, which is asked every `STOP_LOOK`, says that
    /// the person has stopped the session.
    pub(super) fn ask(
        mut self,
        said: &str,
        mut closes: impl FnMut(&[u8]) -> bool + Send + 'static,
        wait: Duration,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let child = &mut self.0;
        let late = Instant::now() + wait;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        // Written and read beside each other and beside the wait: a
        // program that reads nothing, or prints before it has read
        // everything, holds up neither.
        let said = said.to_owned();
        thread::spawn(move || {
            if let Some(mut stdin) = stdin {
                // A program that ended early reads no more, and its exit
                // code says so.
                _ = stdin.write_all(said.as_bytes());
            }
        });
        let (send, printed) = mpsc::channel();
        thread::spawn(move || {
            let (mut bytes, mut closed) = (Vec::new(), false);
            if let Some(stdout) = stdout {
                // One byte more than a reply may hold, so that one too
                // long is known for it.
                let most = REPLY_BYTES_MOST as u64 + 1;
                let mut lines = BufReader::new(stdout.take(most));
                while !closed {
                    let from = bytes.len();
                    match lines.read_until(b'\n', &mut bytes) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => closed = closes(&bytes[from..]),
                    }
                }
            }
            _ = send.send((bytes, closed));
        });
        let (bytes, closed) = loop {
            let left = late.saturating_duration_since(Instant::now());
            match printed.recv_timeout(left.min(STOP_LOOK)) {
                Ok(printed) => break printed,
                Err(_) if stopped() => return Err(halted()),
                Err(mpsc::RecvTimeoutError::Timeout) if !left.is_zero() => {}
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(too_slow(wait));
                }
            }
        };
        if bytes.len() > REPLY_BYTES_MOST {
            return Err(too_much());
        }
        // A reply that is whole does not wait for its program to end.
        let status = loop {
            if closed {
                break None;
            }
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if stopped() => return Err(halted()),
                Ok(None) if Instant::now() < late => thread::sleep(PAUSE),
                Ok(None) | Err(_) => return Err(too_slow(wait)),
            }
        };
        if let Some(status) = status.filter(|status| !status.success()) {
            let how = status.code().map_or_else(
                || "without an exit code".to_owned(),
                |code| format!("with exit code {code}"),
            );
            return Err(ModelError::Final(format!(
                "the harness ended {how}, and what it printed was not taken for a reply. \
                 offhand reads none of what it says of its errors: run the harness by hand to \
                 see them"
            )));
        }
        let reply = String::from_utf8_lossy(&bytes);
        let reply = reply.trim();
        if reply.is_empty() {
            return Err(ModelError::Transient(
                "the harness ended well and printed no reply".to_owned(),
            ));
        }
        Ok(reply.to_owned())
    }
}

impl Started {
    /// The program's standard input and output, once.
    pub(super) fn pipes(&mut self) -> (Option<ChildStdin>, Option<ChildStdout>) {
        (self.0.stdin.take(), self.0.stdout.take())
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}
