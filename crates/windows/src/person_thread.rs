//! The thread of the watch for the person's own input (see `person`), and
//! its end.
//!
//! A low-level hook belongs to the thread that set it: Windows calls it
//! while that thread takes messages, and the hook is gone when the thread
//! has ended. So the hooks cannot outlive this thread, and its end is made
//! certain. It is told to quit twice over: by a message, which wakes it at
//! once, and by `QUIT`, which it looks at each time it wakes, as a timer
//! makes it every `TICK`. It ends, then, also when Windows would not take
//! the message.
//!
//! Dropping a `Thread` waits `END_WITHIN` for that end and no longer. A
//! thread that lives on keeps its `Claim` until it does end, and
//! `InputWatch::start` fails with `io` meanwhile: no watch starts beside
//! hooks that may still write.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WM_QUIT,
    WM_USER,
};

/// How often, in milliseconds, the thread wakes with no message for it.
const TICK: u32 = 50;
/// How long dropping a `Thread` waits for it to end.
pub(crate) const END_WITHIN: Duration = Duration::from_secs(1);

/// Set while the thread of a watch lives: see `Claim`.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Set to end the thread that lives.
static QUIT: AtomicBool = AtomicBool::new(false);

/// The one watch a process has at a time, as the hooks write to statics.
/// The thread of a watch holds it to its end, which clears `RUNNING`.
pub(crate) struct Claim;

impl Claim {
    /// None while a watch runs, or the thread of an earlier one lives on.
    pub(crate) fn take() -> Option<Self> {
        if RUNNING.swap(true, Ordering::SeqCst) {
            return None;
        }
        QUIT.store(false, Ordering::SeqCst);
        Some(Self)
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

/// The timer that wakes the thread every `TICK`, ended when this is
/// dropped.
struct Tick(usize);

impl Tick {
    fn set() -> windows::core::Result<Self> {
        // SAFETY: the call takes numbers, no window and no function to
        // call: Windows posts `WM_TIMER` to the queue of the calling thread.
        match unsafe { SetTimer(None, 0, TICK, None) } {
            0 => Err(windows::core::Error::from_thread()),
            id => Ok(Self(id)),
        }
    }
}

impl Drop for Tick {
    fn drop(&mut self) {
        // SAFETY: the id came from `SetTimer` with no window, on this
        // thread, and the timer is ended once, here.
        _ = unsafe { KillTimer(None, self.0) };
    }
}

/// What the thread does: sets the timer and, through `set`, the hooks, says
/// through `ready` whether it could, and then takes messages, which is when
/// Windows calls the hooks, until it is told to quit: by the message that
/// ends it, or by `QUIT`, which it looks at each time the timer or anything
/// else wakes it. What `set` returned is dropped when this returns or
/// panics, which removes the hooks, and `claim` is let go of after it.
pub(crate) fn run<H>(
    claim: Claim,
    set: fn() -> windows::core::Result<H>,
    ready: &mpsc::Sender<Result<u32, windows::core::Error>>,
) {
    let set = Tick::set().and_then(|tick| Ok((tick, set()?)));
    let mut message = MSG::default();
    // SAFETY: `message` is a live `MSG` for the call to fill. A thread has
    // a message queue from its first call like this one, and the message
    // that ends the watch is posted to it.
    _ = unsafe { PeekMessageW(&raw mut message, None, WM_USER, WM_USER, PM_NOREMOVE) };
    // SAFETY: the call takes no argument.
    let id = unsafe { GetCurrentThreadId() };
    let set = match set {
        Ok(set) => {
            _ = ready.send(Ok(id));
            set
        }
        Err(error) => {
            _ = ready.send(Err(error));
            return;
        }
    };
    while !QUIT.load(Ordering::SeqCst) {
        // SAFETY: `message` is a live `MSG` for the call to fill.
        let got = unsafe { GetMessageW(&raw mut message, None, 0, 0) };
        // 0 is the message that ends the watch, and -1 an error.
        if got.0 <= 0 {
            break;
        }
    }
    drop(set);
    drop(claim);
}

/// Ends the thread behind `handle` through `QUIT` and waits for that,
/// `within` at most. False when it lives on.
pub(crate) fn end(handle: JoinHandle<()>, within: Duration) -> bool {
    QUIT.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + within;
    while !handle.is_finished() && Instant::now() < deadline {
        sleep(Duration::from_millis(1));
    }
    let ended = handle.is_finished();
    if ended {
        _ = handle.join();
    }
    ended
}

/// The running thread of a watch. Dropping it ends the thread, and with it
/// the hooks.
pub(crate) struct Thread {
    handle: Option<JoinHandle<()>>,
    /// The thread's id, for the message that ends it.
    id: u32,
}

impl Thread {
    /// Starts the thread, which sets the hooks through `set`. The error
    /// says why Windows would not, and `claim` is free again by then.
    pub(crate) fn start<H: 'static>(
        claim: Claim,
        set: fn() -> windows::core::Result<H>,
    ) -> Result<Self, String> {
        let (ready, started) = mpsc::channel();
        // A thread that does not start drops `claim` with what it was to
        // run.
        let handle = thread::Builder::new()
            .name("offhand input watch".to_owned())
            .spawn(move || run(claim, set, &ready))
            .map_err(|error| error.to_string())?;
        let why = match started.recv() {
            Ok(Ok(id)) => {
                let handle = Some(handle);
                return Ok(Self { handle, id });
            }
            Ok(Err(error)) => error.message(),
            Err(_) => "its thread ended before it began".to_owned(),
        };
        // The thread is on its way out, and lets go of its claim there.
        _ = handle.join();
        Err(why)
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        // The message wakes the thread at once. When Windows will not take
        // it, `end` ends the thread all the same, within a `TICK`.
        // SAFETY: the call takes numbers and no pointer.
        _ = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(handle) = self.handle.take() {
            end(handle, END_WITHIN);
        }
    }
}
