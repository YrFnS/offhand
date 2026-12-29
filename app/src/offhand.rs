//! Finds the `offhand` CLI and asks it, with a limit on the time and on the
//! length of what it says.

use std::env::{self, consts::EXE_SUFFIX};
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::agents::{Agent, Agents, plain};
use crate::ui::Trouble;

/// How long one call may take.
const LIMIT: Duration = Duration::from_secs(5);

/// Bytes read of what one call prints, far above any true answer.
const LONGEST_ANSWER: u64 = 1024 * 1024;

/// Characters kept of a reason. That of a failed `offhand stop --all` names
/// each agent, with some 100 characters of why, and no name may be cut off:
/// this is room for 200 agents.
const LONGEST_REASON: usize = 20_000;

/// Why there is no answer. `detail` is safe to show.
#[derive(Debug, PartialEq)]
pub struct Failure {
    pub trouble: Trouble,
    pub detail: String,
}

impl Failure {
    fn new(trouble: Trouble, detail: &str) -> Self {
        Self {
            trouble,
            detail: plain(detail, LONGEST_REASON),
        }
    }

    /// Whether offhand ran and did not say what it did, so that a stop may
    /// have been carried out all the same.
    pub fn leaves_doubt(&self) -> bool {
        match self.trouble {
            Trouble::NoAnswer | Trouble::Silent | Trouble::Unreadable => true,
            Trouble::NotFound | Trouble::NotStarted | Trouble::Refused => false,
        }
    }
}

/// What came of asking to stop one agent.
#[derive(Debug, PartialEq)]
pub enum Stop {
    Stopped,
    /// offhand answered, and does not name the agent as stopped.
    LeftRunning,
    /// No agent has the number any more.
    Ended,
    /// The number belongs to another agent now, which was left alone.
    Another,
    /// `offhand stop` ran, and whether it stopped the agent is not known.
    InDoubt(Failure),
}

/// The CLI, as the person named it or as it is found at each call.
pub struct Offhand {
    named: Option<PathBuf>,
    limit: Duration,
}

/// The envelope every command prints with `--json`.
#[derive(Deserialize)]
struct Envelope<T> {
    data: Option<T>,
    error: Option<Said>,
}

#[derive(Deserialize)]
struct Said {
    message: String,
}

/// The `data` of `offhand stop --json`.
#[derive(Deserialize)]
struct Stopped {
    stopped: Vec<u32>,
}

impl Offhand {
    pub fn new(named: Option<PathBuf>) -> Self {
        Self {
            named,
            limit: LIMIT,
        }
    }

    pub fn agents(&self) -> Result<Vec<Agent>, Failure> {
        Ok(self.list()?.agents)
    }

    /// The agents, with what offhand warns of its list beside them.
    pub fn list(&self) -> Result<Agents, Failure> {
        let mut found: Agents = self.ask(&["agents"])?;
        found.agents.sort_by_key(|agent| agent.number);
        found.agents.dedup_by_key(|agent| agent.number);
        Ok(found)
    }

    /// Stops the agent `number` whose `Agent::id` is `id`. offhand is told
    /// both, so another agent that got the number is never stopped. The list
    /// is read first, to say what became of one that is gone. After an error
    /// the agent was not stopped.
    pub fn stop(&self, number: &str, id: &str) -> Result<Stop, Failure> {
        let agents = self.agents()?;
        if !agents.iter().any(|agent| agent.is(number, id)) {
            let taken = agents
                .iter()
                .any(|agent| agent.number.to_string() == number);
            return Ok(if taken { Stop::Another } else { Stop::Ended });
        }
        let done: Stopped = match self.ask(&["stop", number, "--id", id]) {
            Err(failure) if failure.leaves_doubt() => return Ok(Stop::InDoubt(failure)),
            answer => answer?,
        };
        let named = done.stopped.iter().any(|one| one.to_string() == number);
        Ok(if named {
            Stop::Stopped
        } else {
            Stop::LeftRunning
        })
    }

    /// Stops every agent and says how many there were.
    pub fn stop_all(&self) -> Result<usize, Failure> {
        let done: Stopped = self.ask(&["stop", "--all"])?;
        Ok(done.stopped.len())
    }

    /// Starts `offhand run` on `task`, as a person does on the command line,
    /// and returns its program, with what it prints held. `mode` and `app`
    /// are the values of `--mode` and `--app`, each left out when empty: the
    /// config file says the rest. No option answers a question for the person.
    pub fn run(&self, mode: &str, app: &str, task: &str) -> Result<Child, Failure> {
        let mut command = self.command()?;
        command.arg("run");
        for (option, value) in [("--mode", mode), ("--app", app)] {
            if !value.is_empty() {
                command.args([option, value]);
            }
        }
        // One argument, and the last, so that it is the value of no option.
        // offhand has no `--` to end its options with: it reads an argument
        // as one when it is spelt as one or begins with `--`, so a space in
        // front keeps a task that begins with `-` a task.
        if task.starts_with('-') {
            command.arg(format!(" {task}"));
        } else {
            command.arg(task);
        }
        command
            .spawn()
            .map_err(|error| Failure::new(Trouble::NotStarted, &error.to_string()))
    }

    /// `offhand`, with no window of its own, and with what it prints held by
    /// this program.
    fn command(&self) -> Result<Command, Failure> {
        let mut command = Command::new(self.program()?);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        Ok(command)
    }

    /// The program to run: the one the person named, else the one beside
    /// this program, else the first on the `PATH`.
    fn program(&self) -> Result<PathBuf, Failure> {
        if let Some(named) = &self.named {
            // Absolute, because a bare name would be looked up on the PATH.
            return std::path::absolute(named)
                .ok()
                .filter(|path| path.is_file())
                .ok_or_else(|| Failure::new(Trouble::NotFound, &named.to_string_lossy()));
        }
        let own = env::current_exe().unwrap_or_default();
        let path = env::var_os("PATH").unwrap_or_default();
        folders(&own, &path)
            .map(|folder| folder.join(format!("offhand{EXE_SUFFIX}")))
            .find(|program| program.is_file())
            .ok_or_else(|| Failure::new(Trouble::NotFound, ""))
    }

    /// Runs `offhand <arguments> --json` and returns the `data` it answers.
    fn ask<T: DeserializeOwned>(&self, arguments: &[&str]) -> Result<T, Failure> {
        let mut command = self.command()?;
        command.args(arguments).arg("--json");
        let mut child = command
            .spawn()
            .map_err(|error| Failure::new(Trouble::NotStarted, &error.to_string()))?;
        let output = read(child.stdout.take());
        let errors = read(child.stderr.take());
        let code = self.wait(&mut child)?;
        let output = text_of(&output);
        if output.trim().is_empty() {
            // How offhand reports a command it does not know.
            let errors = text_of(&errors);
            // offhand's own refusals begin with its name. Anything else, as
            // of a crash, says nothing of what was done before it.
            return Err(match errors.trim().strip_prefix("offhand: ") {
                Some(said) => Failure::new(Trouble::Refused, said),
                None => Failure::new(Trouble::Silent, &code),
            });
        }
        let unreadable = |detail: &str| Failure::new(Trouble::Unreadable, detail);
        let envelope: Envelope<T> =
            serde_json::from_str(&output).map_err(|error| unreadable(&error.to_string()))?;
        match (envelope.error, envelope.data) {
            (Some(error), _) => Err(Failure::new(Trouble::Refused, &error.message)),
            (None, Some(data)) => Ok(data),
            (None, None) => Err(unreadable("neither `data` nor `error`")),
        }
    }

    /// Waits for `child` to end and returns its exit code, or ends it when
    /// the time is up.
    fn wait(&self, child: &mut Child) -> Result<String, Failure> {
        let end = Instant::now() + self.limit;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    return Ok(status
                        .code()
                        .map_or_else(|| status.to_string(), |code| code.to_string()));
                }
                Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(5)),
                Ok(None) | Err(_) => {
                    // Both fail only for a process that has ended.
                    _ = child.kill();
                    _ = child.wait();
                    let seconds = self.limit.as_secs().to_string();
                    return Err(Failure::new(Trouble::NoAnswer, &seconds));
                }
            }
        }
    }
}

/// Where offhand is looked for: beside the program `own`, then in the folders
/// of `path`. A relative one would depend on where the panel was started.
fn folders(own: &Path, path: &OsStr) -> impl Iterator<Item = PathBuf> {
    let beside = own.parent().map(Path::to_path_buf);
    beside
        .into_iter()
        .chain(env::split_paths(path))
        .filter(|folder| folder.is_absolute())
}

/// Reads `pipe` on a thread of its own, so that a program which fills one
/// pipe while the other is read cannot block.
fn read(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = pipe {
            // What came before an error is still worth showing.
            _ = pipe.take(LONGEST_ANSWER).read_to_end(&mut bytes);
        }
        _ = send.send(bytes);
    });
    receive
}

/// What `read` got, once the program has ended.
fn text_of(pipe: &Receiver<Vec<u8>>) -> String {
    // shortcut: a program that offhand left running with its pipe would keep
    // one reading thread; offhand leaves none, else put it in a job object.
    let bytes = pipe
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
#[path = "offhand_tests.rs"]
pub mod tests;
