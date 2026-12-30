//! The processes that one `open` of an address started on the person's
//! desktop, for the test that called it to end, and no other.
//!
//! The shell starts a browser with the address in its command line. The
//! address is of a port that this test alone listens on, so a process that
//! Windows made after the call and that has the address there is one the
//! call started, and what that process started is the rest of that browser.
//! A browser that ran before the call is none of them: the process the
//! shell starts then hands the address to it and ends. A process is held
//! from the moment it is asked when it was made, and ended through that
//! handle, so what is ended is what was asked about.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use windows::Win32::Foundation::STILL_ACTIVE;
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, GetExitCodeProcess, TerminateProcess};

use super::{Process, wait_for};

/// Where the script below reads the address. In the script itself it would
/// be in the command line of the PowerShell that runs it.
const ADDRESS: &str = "OFFHAND_OPEN_ADDRESS";

/// Every process there is: its id, its parent's id, and whether `address`
/// is in its command line. None when Windows listed none.
fn listed(address: &str) -> Option<Vec<(u32, u32, bool)>> {
    let script = format!(
        "Get-CimInstance Win32_Process | ForEach-Object {{ '{{0}} {{1}} {{2}}' -f $_.ProcessId, \
         $_.ParentProcessId, [int]([string]$_.CommandLine).Contains($env:{ADDRESS}) }}"
    );
    let asked = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &script])
        .env(ADDRESS, address)
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let process = |line: &str| {
        let mut numbers = line.split_whitespace().map(str::parse::<u32>);
        let mut next = || numbers.next()?.ok();
        Some((next()?, next()?, next()? == 1))
    };
    let listed: Vec<_> = String::from_utf8_lossy(&asked.stdout)
        .lines()
        .filter_map(process)
        .collect();
    (!listed.is_empty()).then_some(listed)
}

/// Of `listed`, the ids of the processes that a call at `called` started,
/// each with the moment it was made: one that has the address and was made
/// no earlier than the call, and one whose parent is one of those and that
/// was made no earlier than that parent. `made` says when the process with
/// an id was made, or nothing for one that is not to be counted.
fn ours(
    listed: &[(u32, u32, bool)],
    called: u64,
    mut made: impl FnMut(u32) -> Option<u64>,
) -> Vec<(u32, u64)> {
    let mut ours: Vec<(u32, u64)> = Vec::new();
    loop {
        let known = ours.len();
        for &(id, parent, has_address) in listed {
            let of = |id: u32| {
                ours.iter()
                    .find(|(ours, _)| *ours == id)
                    .map(|(_, made)| *made)
            };
            let parent = of(parent);
            if of(id).is_some() || !(has_address || parent.is_some()) {
                continue;
            }
            // Windows gives the id of a process that ended to a later one,
            // which is no parent of a process made before it.
            let since = parent.unwrap_or(called);
            if let Some(made) = made(id).filter(|at| *at >= since) {
                ours.push((id, made));
            }
        }
        if ours.len() == known {
            return ours;
        }
    }
}

/// Whether `process` has not ended.
fn runs(process: &Process) -> bool {
    let mut code = 0;
    // SAFETY: the handle is open with the right this call needs, and the
    // pointer is to `code`, which the call fills.
    let asked = unsafe { GetExitCodeProcess(process.0, &raw mut code) };
    asked.is_ok() && code == STILL_ACTIVE.0 as u32
}

/// The processes that the `open` of `address`, called at `called`, started
/// and that still run, each held open. None when Windows listed no
/// processes.
pub fn of(address: &str, called: u64) -> Option<Vec<Process>> {
    let listed = listed(address)?;
    let mut held: Vec<(u32, u64, Process)> = Vec::new();
    let made = |id: u32| {
        // Asked once: the handle it was asked through is the one kept.
        if let Some((_, made, _)) = held.iter().find(|(known, ..)| *known == id) {
            return Some(*made);
        }
        let process = Process::held(id).filter(runs)?;
        let made = process.made()?;
        held.push((id, made, process));
        Some(made)
    };
    let ours = ours(&listed, called, made);
    held.retain(|(id, ..)| ours.iter().any(|(ours, _)| ours == id));
    Some(held.into_iter().map(|(.., process)| process).collect())
}

/// Ends `processes`, and says whether all were gone within patience.
pub fn end(processes: &[Process]) -> bool {
    for process in processes {
        // SAFETY: the handle is open with the right to end its process. A
        // process that has ended already makes the call fail.
        _ = unsafe { TerminateProcess(process.0, 1) };
    }
    wait_for(|| (!processes.iter().any(runs)).then_some(())).is_some()
}

#[test]
fn only_what_the_call_started_is_told_as_its_own() {
    // Each process's id, its parent's id, and whether it has the address.
    let listed = [
        (1, 0, false),
        // Listed before its parent, which is listed before its own.
        (12, 11, false),
        (11, 10, false),
        (10, 1, true),
        // It has the address and was made before the call.
        (20, 1, true),
        (21, 20, false),
        // Older than the process that has its parent's id now.
        (30, 10, false),
        // Made after the call, by another.
        (40, 1, false),
        (41, 40, false),
    ];
    let made = |id: u32| match id {
        10 => Some(100),
        11 => Some(110),
        12 => Some(120),
        20 | 30 => Some(99),
        21 | 40 | 41 => Some(150),
        _ => None,
    };
    assert_eq!(ours(&listed, 100, made), [(10, 100), (11, 110), (12, 120)]);
}
