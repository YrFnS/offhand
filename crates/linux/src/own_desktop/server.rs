//! The two programs a desktop of offhand's own needs, which offhand finds
//! installed and never installs: an X server with no screen of its own
//! (`Xvfb`), and the session bus (`dbus-daemon`) that the accessibility bus
//! of that desktop is started by.
//!
//! Each is started from one thread, which stays for as long as they do: the
//! kernel ends them when that thread is gone, however offhand ended.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::printable;

use super::room::Room;
use crate::desktop_entry;
use crate::xdg::Places;

/// The X server, by the name of its program.
pub(crate) const X_SERVER: &str = "Xvfb";
/// The session bus, by the name of its program.
pub(crate) const BUS: &str = "dbus-daemon";

/// How long each of the two may take until it says where it listens. The X
/// server has its keyboard built by another program first.
pub(crate) const STARTS: Duration = Duration::from_secs(10);
/// How long an X server that is asked to end may take: it takes its socket
/// and its lock file away, which one that is killed leaves.
const ENDS: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_millis(5);
/// The most characters of what the X server said that an error repeats.
const SAID_CHARS: usize = 200;

const TERMINATE: i32 = 15;
/// `PR_SET_PDEATHSIG`: the signal a process gets when the thread that
/// started it is gone.
const PARENT_GONE: i32 = 1;

// SAFETY: the signatures are those of `kill(2)` and `prctl(2)`, which std
// already links. Given the option above and four numbers, `prctl` reads and
// writes no memory of this process, and neither does `kill`.
unsafe extern "C" {
    safe fn kill(process: i32, signal: i32) -> i32;
    safe fn prctl(option: i32, one: u64, two: u64, three: u64, four: u64) -> i32;
}

/// Where the two programs are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Programs {
    pub(crate) server: PathBuf,
    pub(crate) bus: PathBuf,
}

/// The two programs, in the folders of `$PATH`, or what to install.
pub(crate) fn find(places: &Places) -> Result<Programs, Error> {
    let server = desktop_entry::program(X_SERVER, places);
    let bus = desktop_entry::program(BUS, places);
    match (server, bus) {
        (Some(server), Some(bus)) => Ok(Programs { server, bus }),
        (server, _) => {
            let (program, what, packages) = if server.is_none() {
                (
                    X_SERVER,
                    "an X server that has no screen",
                    "`xvfb` on Debian and Ubuntu, `xorg-server-xvfb` on Arch, \
                     `xorg-x11-server-Xvfb` on Fedora",
                )
            } else {
                (BUS, "the session bus", "`dbus` or `dbus-daemon`")
            };
            Err(Error::new(
                ErrorCode::Unsupported,
                format!(
                    "a desktop of the agent's own needs {what} on Linux, and no program `{program}` \
                     is in a folder of PATH. offhand installs nothing: ask the person to install \
                     it ({packages}), or choose --desktop person"
                ),
            ))
        }
    }
}

/// A server that runs, and ends when this is dropped.
pub(crate) struct Server(Child);

impl Server {
    /// Whether it has ended by itself.
    pub(crate) fn ended(&mut self) -> bool {
        !matches!(self.0.try_wait(), Ok(None))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let until = Instant::now() + ENDS;
        if let Ok(id) = i32::try_from(self.0.id())
            && !self.ended()
        {
            // It is not waited for yet, so the id is still its own.
            _ = kill(id, TERMINATE);
        }
        while !self.ended() {
            if Instant::now() >= until {
                _ = self.0.kill();
                _ = self.0.wait();
                return;
            }
            sleep(LOOK);
        }
    }
}

fn io(message: String) -> Error {
    Error::new(ErrorCode::Io, message)
}

/// Starts `command`, which ends with the calling thread, and returns what it
/// prints first: where it listens.
fn started(command: &mut Command, program: &str) -> Result<(Server, String), Error> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .process_group(0);
    // SAFETY: between the fork and the start of the program only `prctl` is
    // called, which is one system call: it takes no lock and no memory.
    unsafe {
        command.pre_exec(|| {
            let end = u64::from(TERMINATE.unsigned_abs());
            _ = prctl(PARENT_GONE, end, 0, 0, 0);
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|error| io(format!("Linux could not start `{program}`: {error}")))?;
    let printed = child.stdout.take();
    let server = Server(child);
    let line = printed.and_then(|printed| first_line(printed, STARTS));
    let line = line.ok_or_else(|| {
        let waited = STARTS.as_secs();
        io(format!(
            "`{program}` was started and did not say within {waited} s where it listens"
        ))
    })?;
    Ok((server, line))
}

/// The first line of `printed`, or None when none comes within `limit`.
fn first_line(printed: ChildStdout, limit: Duration) -> Option<String> {
    let (tell, told) = mpsc::channel();
    // It ends with the line, or with the program, which the caller ends.
    let read = move || {
        let mut line = String::new();
        let read = BufReader::new(printed).read_line(&mut line);
        _ = tell.send(read.is_ok().then_some(line));
    };
    thread::Builder::new()
        .name("offhand reads a server".to_owned())
        .spawn(read)
        .ok()?;
    let line = told.recv_timeout(limit).ok()??;
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// Starts the X server `program` with one screen of `size` pixels, which
/// takes only programs that hold the key of `room`. It chooses its number
/// itself, one that no other server has, and returns it.
pub(crate) fn x_server(
    program: &Path,
    room: &Room,
    (width, height): (u32, u32),
) -> Result<(Server, u16), Error> {
    let log = room.server_log();
    let said = File::create(&log).map_or_else(|_| Stdio::null(), Stdio::from);
    let mut command = Command::new(program);
    command
        .args(["-displayfd", "1", "-screen", "0"])
        .arg(format!("{width}x{height}x24"))
        .args(["-nolisten", "tcp", "-noreset", "-auth"])
        .arg(room.key_file())
        .stderr(said);
    let (server, number) = started(&mut command, X_SERVER).map_err(|error| {
        let said = fs::read_to_string(&log).unwrap_or_default();
        let last = said.lines().rev().find(|line| !line.trim().is_empty());
        last.map_or_else(
            || error.clone(),
            |last| {
                let last: String = last.trim().chars().take(SAID_CHARS).collect();
                io(format!("{}: {}", error.message, printable(&last)))
            },
        )
    })?;
    let number = number.parse().map_err(|_| {
        let said: String = number.chars().take(SAID_CHARS).collect();
        io(format!(
            "`{X_SERVER}` said `{}` where the number of its display was due",
            printable(&said)
        ))
    })?;
    Ok((server, number))
}

/// Starts the session bus `program` in `room`, whose own programs get
/// `variables` beside the ones offhand runs with, less those in `without`.
pub(crate) fn bus(
    program: &Path,
    room: &Room,
    variables: &[(&str, OsString)],
    without: &[&str],
) -> Result<Server, Error> {
    let mut command = Command::new(program);
    command
        .args(["--session", "--nofork", "--nopidfile", "--print-address=1"])
        .arg(format!("--address={}", room.bus_address()))
        .stderr(Stdio::null())
        .envs(variables.iter().map(|(name, value)| (name, value)));
    without.iter().for_each(|name| _ = command.env_remove(name));
    started(&mut command, BUS).map(|(server, _)| server)
}
