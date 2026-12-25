//! A pipe that broke ends no call and no program, tried in a program of its
//! own that does as a C program: it leaves the signal as the system has it.

use std::ffi::{c_int, c_void};
use std::io::{ErrorKind, Write as _, pipe};
use std::os::unix::process::ExitStatusExt as _;
use std::process::Command;
use std::ptr::null_mut;
use std::thread;

use super::broken_pipe::Blocked;

const DOES: &str = "OFFHAND_TEST_BROKEN_PIPE";
const THIS: &str = "broken_pipe_tests::a_program_that_leaves_the_signal_alone";
const SIGPIPE: c_int = 13;

unsafe extern "C" {
    fn signal(signal: c_int, handler: *mut c_void) -> *mut c_void;
}

/// Writes to a pipe that nobody reads.
fn breaks() -> Option<ErrorKind> {
    let (read, mut write) = pipe().expect("a pipe");
    drop(read);
    write.write_all(b"a").err().map(|error| error.kind())
}

/// Run as a test it does nothing. Started by the test below it writes to broken
/// pipes, `blocked` or not.
#[test]
fn a_program_that_leaves_the_signal_alone() {
    let Ok(does) = std::env::var(DOES) else {
        return;
    };
    // SAFETY: a null handler is the usual one of the system, `SIG_DFL`.
    unsafe { signal(SIGPIPE, null_mut()) };
    if does == "blocked" {
        let _blocked = Blocked::new();
        assert_eq!(breaks(), Some(ErrorKind::BrokenPipe));
        let inside = thread::spawn(breaks).join().expect("it ends");
        assert_eq!(inside, Some(ErrorKind::BrokenPipe));
        // And one in another, as where a call calls.
        drop(Blocked::new());
        assert_eq!(breaks(), Some(ErrorKind::BrokenPipe));
    } else {
        breaks();
    }
}

#[test]
fn a_broken_pipe_ends_no_program_that_has_offhand_in_it() {
    let ends = |does: &str| {
        let mut command = Command::new(std::env::current_exe().expect("this program"));
        let command = command.args([THIS, "--exact"]).env(DOES, does);
        command.output().expect("it runs").status
    };
    assert_eq!(ends("not").signal(), Some(SIGPIPE), "nothing to keep from");
    assert!(ends("blocked").success());
}
