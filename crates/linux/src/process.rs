//! What `/proc` says of one process: when it started, and its name.

use std::fs;
use std::path::Path;

/// When the process `pid` started and the name of its program, read so
/// that both are of one process: the start is read again after the name,
/// and a process that ended meanwhile, whose id another may have taken,
/// gives nothing. No start when `/proc` does not show the process.
pub(crate) fn read(pid: u32) -> (Option<u64>, String) {
    let began = started(pid);
    let name = name(pid);
    if started(pid) == began {
        (began, name)
    } else {
        (None, String::new())
    }
}

/// When the process started, in the clock ticks since boot the kernel
/// counts in. An id together with this names one process and no later one.
fn started(pid: u32) -> Option<u64> {
    start_field(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// The start time in the text of `/proc/<pid>/stat`: its field 22. The
/// name in field 2 may hold spaces and brackets, so the fields are counted
/// from the last closing bracket, which ends it.
pub(crate) fn start_field(stat: &str) -> Option<u64> {
    let (_, after_name) = stat.rsplit_once(')')?;
    after_name.split_ascii_whitespace().nth(19)?.parse().ok()
}

/// The file name of the program the process runs. When the kernel will
/// not say which file that is, as for another user's process, the name
/// the kernel keeps for the process itself, which it cuts to 15 bytes.
/// Empty when neither can be read.
fn name(pid: u32) -> String {
    let program = fs::read_link(format!("/proc/{pid}/exe")).ok();
    let program = program.as_deref().and_then(Path::file_name);
    program.map_or_else(
        || {
            let kept = fs::read_to_string(format!("/proc/{pid}/comm"));
            kept.map_or_else(|_| String::new(), |name| name.trim_end().to_owned())
        },
        |name| file_name(&name.to_string_lossy()),
    )
}

/// The kernel writes ` (deleted)` after the path of a program whose file
/// was replaced while it ran, as an update does.
pub(crate) fn file_name(name: &str) -> String {
    name.strip_suffix(" (deleted)").unwrap_or(name).to_owned()
}
