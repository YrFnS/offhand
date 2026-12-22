//! A program that runs already: whether a second copy of it may start on the
//! agent's own desktop.
//!
//! An app that allows one instance hands a second start to the copy that
//! runs, which may then bring its window to the front of the desktop it is
//! on. On the person's desktop that would take their screen, on the own
//! desktop of another agent it takes nobody's. So a copy counts for nothing
//! only when both of these are seen, and any other copy refuses the start:
//! - It is in a job of an offhand's own desktop (see `own_desktop::job`),
//!   which says that it was started there. That holds for a copy with no
//!   window, or none yet. It does not hold once that offhand has ended: the
//!   copy ends with it, and is refused until it has.
//! - None of the windows of the person's desktop is its, hidden ones too: a
//!   program may put a window on another desktop than its own.
//!
//! A copy in no such job may be one that another offhand has just made and
//! not yet put in its job, so it is looked at again for `PLACED`.
//!
//! What a job's name allows. Any program of the person's can make a desktop
//! and a job called as offhand calls its own, and put a process in it. A
//! copy it puts there still refuses the start while it has a window on the
//! person's desktop. With none it counts as another agent's, and could be
//! handed a start and then show a window: what such a program can do to the
//! person's screen without offhand.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::WindowHandle;
use offhand_core::text::printable;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

use super::{LOOK, elsewhere, ended, of_program, runs_elsewhere};
use crate::mapping::app_name;
use crate::open::{failed, on_shell_thread};
use crate::own_desktop::OwnDesktop;
use crate::own_desktop::job::Agents;
use crate::window_list;

/// How long a copy in no agent's job is given to be put in one. Another
/// offhand does so right after it has made the process.
pub(super) const PLACED: Duration = Duration::from_secs(1);

/// A running copy of a program that this desktop's jobs do not hold.
#[derive(Debug, Clone, Copy)]
pub(super) struct Running {
    pub(super) id: u32,
    /// A job of an offhand's own desktop holds it.
    pub(super) agents: bool,
    /// It has a window, shown or hidden, on the person's desktop.
    pub(super) on_the_persons: bool,
}

/// What the copies of a program say of a second start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Start {
    /// Every copy is on the own desktop of another agent.
    Beside,
    /// One is in no agent's job, and has no window on the person's desktop.
    Unplaced,
    /// One has a window on the person's desktop.
    Refused,
}

pub(super) fn judged(copies: &[Running]) -> Start {
    if copies.iter().any(|copy| copy.on_the_persons) {
        Start::Refused
    } else if copies.iter().all(|copy| copy.agents) {
        Start::Beside
    } else {
        Start::Unplaced
    }
}

/// Whether the program at `path` runs on the own desktop of another agent,
/// or `refused` when a copy runs that is, or may be, on the person's.
pub(super) fn another_agents(
    own: &OwnDesktop,
    path: &str,
    timeout: Duration,
) -> Result<bool, Error> {
    let copies = copies(own, path, timeout)?;
    match judged(&copies) {
        Start::Beside => Ok(!copies.is_empty()),
        Start::Unplaced | Start::Refused => Err(refused(path)),
    }
}

/// The id of every running copy of the program at `path` that `own` does
/// not hold and that is not known to be another agent's.
pub(crate) fn not_agents(
    own: &OwnDesktop,
    path: &str,
    timeout: Duration,
) -> Result<Vec<u32>, Error> {
    let copies = copies(own, path, timeout)?.into_iter();
    let others = copies.filter(|copy| !copy.agents || copy.on_the_persons);
    Ok(others.map(|copy| copy.id).collect())
}

/// Every running copy of the program at `path` that `own` does not hold.
/// While what they say is that one is `Unplaced`, they are looked at again,
/// for `PLACED` at the longest.
fn copies(own: &OwnDesktop, path: &str, timeout: Duration) -> Result<Vec<Running>, Error> {
    let began = Instant::now();
    loop {
        let copies = look(own, path, timeout)?;
        if judged(&copies) != Start::Unplaced || began.elapsed() >= PLACED {
            return Ok(copies);
        }
        sleep(LOOK);
    }
}

/// One look at them.
fn look(own: &OwnDesktop, path: &str, timeout: Duration) -> Result<Vec<Running>, Error> {
    // Asked first, since most programs run nowhere else.
    if !runs_elsewhere(path, |process| own.holds(process))? {
        return Ok(Vec::new());
    }
    // The jobs are read before the processes: the copy of an offhand that
    // starts in between is looked at again.
    let agents = Agents::find()?;
    let copies = of_program(path, |id, process| {
        let counts = !ended(process) && !own.holds(process);
        counts.then(|| (id, agents.hold(process)))
    })?;
    // Each handle keeps the apps of an offhand that is killed running, so
    // none is held for longer than that.
    drop(agents);
    let theirs = on_shell_thread(timeout, makers)?;
    let placed = copies.into_iter().map(|(id, agents)| Running {
        id,
        agents,
        on_the_persons: theirs.contains(&id),
    });
    Ok(placed.collect())
}

fn refused(path: &str) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` is already running outside the agent's own desktop. A second start could \
             hand over to that one and bring its window to the front of the person's \
             screen, so nothing was started",
            printable(path)
        ),
    )
}

/// The id of the process that made each top-level window, shown or hidden,
/// of the desktop the calling thread is on. A thread started for it is on
/// the person's (see `own_desktop`'s note on threads).
fn makers() -> Result<Vec<u32>, Error> {
    let windows = window_list::top_level(None);
    let windows = windows.map_err(|error| failed("list the person's windows", &error))?;
    let made_by = |window| {
        let mut process = 0_u32;
        // SAFETY: the pointer is to `process`, which the call fills; a
        // window that has gone leaves it zero.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
        process
    };
    Ok(windows.into_iter().map(made_by).collect())
}

/// The windows of `own`, each with its app.
pub(super) fn windows(own: &OwnDesktop) -> Result<Vec<(WindowHandle, String)>, Error> {
    let listed = window_list::list(Some(own.handle()));
    let listed = listed.map_err(|error| failed("list the windows opened", &error))?;
    let listed = listed.into_iter();
    Ok(listed.map(|(at, _)| (at.handle, at.app)).collect())
}

/// Waits for a window of the program at `path`, which was started on `own`
/// while another agent had it open, or for any window that is not among
/// `before`. With none after `timeout` a copy that still runs here is slow,
/// which is no error, as it is none for an agent that is alone. It fails
/// when none runs any more, and says where the app may be.
pub(super) fn came(
    own: &OwnDesktop,
    path: &str,
    before: &[(WindowHandle, String)],
    timeout: Duration,
) -> Result<(), Error> {
    let (began, app) = (Instant::now(), app_name(path));
    loop {
        let now = windows(own)?;
        if (now.iter()).any(|window| window.1 == app || !before.contains(window)) {
            return Ok(());
        }
        if began.elapsed() >= timeout {
            break;
        }
        sleep(LOOK);
    }
    if !elsewhere(path, |process| !own.holds(process))?.is_empty() {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` was started and has ended, with no window on this agent's own desktop. Another \
             agent has it open on a desktop of its own, and it probably handed over to that \
             copy, as an app does that allows one instance. `observe` shows what is here; do \
             not open it again: use another app, or wait until the other agent has ended",
            printable(path)
        ),
    ))
}
