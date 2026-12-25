//! An end of the process while it holds a key or a button down.
//!
//! The X server lets go of nothing when the program that pressed it ends. So
//! from a press to its release, Ctrl+C in the terminal and the signals that
//! ask a program to end do not end this one at once: they are noted, the next
//! look at the stop key is `refused`, which ends the batch, core lets go of
//! what is down, and the last release sends the signal once more, with what it
//! did before. A second one, sent meanwhile, ends the program there.
//!
//! `SIGKILL` cannot be put off. Nothing here runs while no key is down.

use std::ffi::c_int;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, PoisonError};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::InputEvent;

/// What a signal does: the address of a function, or one of the two below.
type Does = usize;
const DEFAULT: Does = 0;
const IGNORE: Does = 1;
/// `SIGHUP`, `SIGINT`, `SIGQUIT` and `SIGTERM`, the same on every Linux.
const ENDS: [c_int; 4] = [1, 2, 3, 15];

// SAFETY: these are the functions of the C library that std links, as POSIX
// has them; a handler is passed and returned as the address it is.
unsafe extern "C" {
    fn signal(number: c_int, does: Does) -> Does;
    fn raise(number: c_int) -> c_int;
}

/// The signal that came while something was down, 0 for none.
static ASKED: AtomicI32 = AtomicI32::new(0);
static HELD: Mutex<Held> = Mutex::new(Held {
    owed: Vec::new(),
    before: Vec::new(),
});

struct Held {
    /// The release of each key and button that is down.
    owed: Vec<InputEvent>,
    /// What each of `ENDS` did before, while something is down.
    before: Vec<(c_int, Does)>,
}

extern "C" fn asked(number: c_int) {
    ASKED.store(number, Ordering::SeqCst);
    // SAFETY: `signal` may be called in a handler, and the number is the one
    // this handler was given.
    unsafe { signal(number, DEFAULT) };
}

impl Held {
    fn puts_off(&mut self) {
        for number in ENDS {
            // SAFETY: the number is a signal that a program may handle, and
            // `asked` is a function for one that lives as long as the program
            // and does only what a handler may.
            let before = unsafe { signal(number, asked as *const () as Does) };
            if before == IGNORE {
                // As under `nohup`: it goes on being ignored.
                // SAFETY: as above.
                unsafe { signal(number, IGNORE) };
            } else {
                self.before.push((number, before));
            }
        }
    }

    fn goes_on(&mut self) {
        for (number, before) in self.before.drain(..) {
            // SAFETY: it is what the same call said the signal did before.
            unsafe { signal(number, before) };
        }
        let number = ASKED.swap(0, Ordering::SeqCst);
        if number != 0 {
            // SAFETY: the number is one the system gave the handler.
            unsafe { raise(number) };
        }
    }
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
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        if held.owed.is_empty() {
            held.puts_off();
        }
        if !held.owed.contains(&release) {
            held.owed.push(release);
        }
    }
    post()?;
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if held.owed.contains(event) {
        held.owed.retain(|owed| owed != event);
        if held.owed.is_empty() {
            held.goes_on();
        }
    }
    Ok(())
}

/// `refused` once the process was asked to end while something is down.
pub(crate) fn looked() -> Result<(), Error> {
    if ASKED.load(Ordering::SeqCst) == 0 {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "offhand was told to end while it held a key or a button down",
    ))
}
