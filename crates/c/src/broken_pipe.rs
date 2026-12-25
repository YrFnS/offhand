//! Keeps a pipe that broke from ending the program that has offhand in it.
//!
//! offhand writes to pipes and sockets whose other end can be gone: the
//! session behind this library, an X server that broke down. Linux then sends
//! `SIGPIPE` to the thread that wrote, and that ends a program which did not
//! say otherwise. A Rust program says so before its `main`. A C program mostly
//! does not, and what it does with its signals is no business of a library.
//!
//! So the signal is blocked where offhand's own code runs and nowhere else: in
//! the thread that calls, for as long as the call takes, and in every thread
//! that is started meanwhile, which has the mask of the one that started it.
//! The write then fails with an error, as the code expects. A program that
//! offhand starts gets the usual mask back from the standard library.

use std::ffi::{c_int, c_ulong, c_void};
use std::mem::size_of;
use std::ptr::null_mut;

// The numbers of x86 and ARM, the two this is built for (`lib.rs`).
const SIGPIPE: c_int = 13;
const SIG_BLOCK: c_int = 0;
const SIG_SETMASK: c_int = 2;

/// C's `sigset_t`, 1024 bits in every C library of Linux.
#[repr(C)]
#[derive(Clone, Copy)]
struct Signals([c_ulong; 128 / size_of::<c_ulong>()]);

const NONE: Signals = Signals([0; 128 / size_of::<c_ulong>()]);

/// C's `timespec` of no time at all, however wide its two numbers are.
#[repr(C)]
struct NoTime([u64; 2]);

unsafe extern "C" {
    fn sigaddset(set: *mut Signals, signal: c_int) -> c_int;
    fn sigismember(set: *const Signals, signal: c_int) -> c_int;
    fn sigpending(set: *mut Signals) -> c_int;
    fn pthread_sigmask(how: c_int, set: *const Signals, old: *mut Signals) -> c_int;
    fn sigtimedwait(set: *const Signals, info: *mut c_void, wait: *const NoTime) -> c_int;
}

/// `SIGPIPE` and no other signal.
fn pipe() -> Signals {
    let mut set = NONE;
    // SAFETY: `set` is as large as the C library's own, and all zeros is its
    // empty set. The signal has a number that every set takes.
    unsafe { sigaddset(&raw mut set, SIGPIPE) };
    set
}

fn has(set: &Signals) -> bool {
    // SAFETY: `set` is as large as the C library's own.
    unsafe { sigismember(set, SIGPIPE) == 1 }
}

/// Whether one waits for this thread.
fn waits() -> bool {
    let mut set = NONE;
    // SAFETY: `set` is as large as the C library's own, which the call fills.
    unsafe { sigpending(&raw mut set) };
    has(&set)
}

/// The signal is blocked in this thread until this is dropped, there.
pub struct Blocked {
    /// The signals that were blocked before.
    was: Signals,
    /// Whether one waited then, which is the program's.
    waited: bool,
    /// The mask is the thread's, so this stays in it.
    _here: std::marker::PhantomData<*const ()>,
}

impl Blocked {
    pub fn new() -> Self {
        let mut was = NONE;
        // SAFETY: both sets are as large as the C library's own, the first is
        // only read, and the second is filled.
        unsafe { pthread_sigmask(SIG_BLOCK, &pipe(), &raw mut was) };
        Self {
            was,
            waited: waits(),
            _here: std::marker::PhantomData,
        }
    }
}

impl Drop for Blocked {
    fn drop(&mut self) {
        // One that offhand's own writing brought would be delivered as soon as
        // it is blocked no more, so it is taken away first.
        if !has(&self.was) && !self.waited && waits() {
            // SAFETY: the set and the time are only read, and no more is asked
            // of the signal. It does not wait.
            unsafe { sigtimedwait(&pipe(), null_mut(), &NoTime([0; 2])) };
        }
        // SAFETY: the set is the one that this thread had, and is only read.
        unsafe { pthread_sigmask(SIG_SETMASK, &self.was, null_mut()) };
    }
}
