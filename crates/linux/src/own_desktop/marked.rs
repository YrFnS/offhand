//! The programs started on a desktop of offhand's own, told by a variable in
//! the environment each was started with, which what they start inherits.
//! That holds for a program that leaves its process group and for one the
//! session bus of that desktop started, neither of which a list of started
//! programs would hold. One that clears its environment is not told; as a
//! program with a window it ends with the X server all the same.

use std::fs;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::process;

/// The variable: the mark of the desktop, and after a dot the number of the
/// start.
pub(crate) const NAME: &str = "OFFHAND_OWN_DESKTOP";

/// How long a program is given to end by itself once it is asked to.
const ASKED: Duration = Duration::from_millis(500);
const LOOK: Duration = Duration::from_millis(10);

/// `SIGTERM` and `SIGKILL`, by the numbers they have on every Linux.
const TERMINATE: i32 = 15;
const KILL: i32 = 9;

// SAFETY: the signature is that of `kill(2)`, which std already links. It
// takes two numbers and reads and writes no memory of this process.
unsafe extern "C" {
    safe fn kill(process: i32, signal: i32) -> i32;
}

/// Whether the environment `environ`, as `/proc/<pid>/environ` holds it,
/// marks a program of the desktop `mark`: of any start, or of the start
/// `start` alone.
pub(crate) fn holds(environ: &[u8], mark: &str, start: Option<usize>) -> bool {
    let mut variables = environ.split(|byte| *byte == 0);
    variables.any(|variable| {
        let held = variable.strip_prefix(NAME.as_bytes());
        let held = held.and_then(|held| held.strip_prefix(b"="));
        let held = held.and_then(|held| held.strip_prefix(mark.as_bytes()));
        match (held, start) {
            (Some(rest), None) => rest.is_empty() || rest.starts_with(b"."),
            (Some(rest), Some(start)) => rest == format!(".{start}").as_bytes(),
            (None, _) => false,
        }
    })
}

/// Whether the environment marks a program of any desktop of offhand's own.
pub(crate) fn of_any(environ: &[u8]) -> bool {
    let mut variables = environ.split(|byte| *byte == 0);
    variables.any(|variable| {
        let held = variable.strip_prefix(NAME.as_bytes());
        held.is_some_and(|held| held.starts_with(b"="))
    })
}

/// The ids of the processes there are now.
pub(crate) fn processes() -> Vec<u32> {
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .collect()
}

/// The environment `process` was started with. Empty for one of another
/// user, and for one that has ended.
pub(crate) fn environ(process: u32) -> Vec<u8> {
    fs::read(format!("/proc/{process}/environ")).unwrap_or_default()
}

/// The processes of the desktop `mark` that run now, but this one.
pub(crate) fn of(mark: &str, start: Option<usize>) -> Vec<u32> {
    let others = processes().into_iter();
    others
        .filter(|&process| process != std::process::id())
        .filter(|&process| holds(&environ(process), mark, start))
        .collect()
}

/// Sends `signal` to each of `these` that is still marked: an id may be
/// another process's by now.
fn send(these: &[u32], mark: &str, signal: i32) {
    for &one in these {
        if let Ok(id) = i32::try_from(one)
            && holds(&environ(one), mark, None)
        {
            // One that ended meanwhile is none that is left.
            _ = kill(id, signal);
        }
    }
}

/// Ends every program of the desktop `mark`: each is asked to, and one that
/// is still there after a moment is ended. What those start meanwhile is
/// ended with them.
pub(crate) fn end(mark: &str) {
    let until = Instant::now() + ASKED;
    let mut asked: Vec<(u32, Option<u64>)> = Vec::new();
    loop {
        let left = of(mark, None);
        if left.is_empty() {
            return;
        }
        if Instant::now() >= until {
            send(&left, mark, KILL);
            // Once more, for what one of them started a moment before.
            sleep(LOOK);
            return send(&of(mark, None), mark, KILL);
        }
        for one in left {
            let known = (one, process::read(one).0);
            if !asked.contains(&known) {
                send(&[one], mark, TERMINATE);
                asked.push(known);
            }
        }
        sleep(LOOK);
    }
}
