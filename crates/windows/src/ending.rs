//! An end of the process while it holds a key or a button down.
//!
//! Windows lets go of nothing when the program that pressed it ends. So from
//! a press to its release, Ctrl+C in the console, a console that is closed and
//! the end of the person's session do not end this program at once: Windows
//! calls `asked` on a thread of its own, the next look at the stop key is
//! `refused`, which ends the batch, core lets go of what is down, and `asked`
//! hands on once the last release went out, or after `PATIENCE`.
//!
//! A program that another one ends with `TerminateProcess`, as the Task
//! Manager does, is asked nothing. Nothing here runs while no key is down.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::InputEvent;
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::core::BOOL;

/// How long an end waits for the releases. Windows itself gives a closed
/// console five seconds.
const PATIENCE: Duration = Duration::from_secs(3);

static ASKED: AtomicBool = AtomicBool::new(false);
/// Whether `OWED` holds anything.
static DOWN: AtomicBool = AtomicBool::new(false);
/// The release of each key and button that is down.
static OWED: Mutex<Vec<InputEvent>> = Mutex::new(Vec::new());

pub(crate) unsafe extern "system" fn asked(_what: u32) -> BOOL {
    ASKED.store(true, Ordering::SeqCst);
    let until = Instant::now() + PATIENCE;
    while DOWN.load(Ordering::SeqCst) && Instant::now() < until {
        sleep(Duration::from_millis(5));
    }
    // Not handled: what ends the program comes next.
    false.into()
}

/// Has Windows call `asked` before it ends the program, or no longer. A
/// program with no console gets no such call, and one where this fails ends as
/// it always did.
fn puts_off(on: bool) {
    // What the program was asked before is over: it did not end then.
    ASKED.store(false, Ordering::SeqCst);
    DOWN.store(on, Ordering::SeqCst);
    // SAFETY: `asked` has the form the call wants and lives as long as the
    // program.
    _ = unsafe { SetConsoleCtrlHandler(Some(asked), on) };
}

/// The release of what `event` presses, if it presses anything.
fn release(event: &InputEvent) -> Option<InputEvent> {
    match event {
        InputEvent::KeyDown(key) => Some(InputEvent::KeyUp(*key)),
        InputEvent::ButtonDown(button) => Some(InputEvent::ButtonUp(*button)),
        InputEvent::KeyUp(_)
        | InputEvent::ButtonUp(_)
        | InputEvent::PointerMove { .. }
        | InputEvent::Wheel { .. }
        | InputEvent::Text(_) => None,
    }
}

/// Posts `event` through `post`, and puts an end of the process off for as
/// long as something is down.
pub(crate) fn posting(
    event: &InputEvent,
    post: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    if let Some(release) = release(event) {
        let mut owed = OWED.lock().unwrap_or_else(PoisonError::into_inner);
        if owed.is_empty() {
            puts_off(true);
        }
        if !owed.contains(&release) {
            owed.push(release);
        }
    }
    post()?;
    let mut owed = OWED.lock().unwrap_or_else(PoisonError::into_inner);
    if owed.contains(event) {
        owed.retain(|owed| owed != event);
        if owed.is_empty() {
            puts_off(false);
        }
    }
    Ok(())
}

/// `refused` once the process was asked to end while something is down.
pub(crate) fn looked() -> Result<(), Error> {
    if !ASKED.load(Ordering::SeqCst) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "offhand was told to end while it held a key or a button down",
    ))
}
