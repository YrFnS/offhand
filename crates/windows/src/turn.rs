//! Turns between the offhands of one person: what one of them does alone
//! while the others wait. Each kind of work has a mutex of its own name,
//! which Windows gives to one thread at a time and frees when that thread
//! ends, however it ends.

use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::{HSTRING, Owned};

/// How long one waits for its turn. Another needs some milliseconds to take
/// a folder, and to start an app as long as that takes to be ready.
const TURN: Duration = Duration::from_secs(10);

/// The most characters of a program's file name that name its mutex: Windows
/// takes 260 for the whole name.
const NAME_CHARS: usize = 200;

/// This thread's turn, until it is dropped.
pub(crate) struct Turn(Owned<HANDLE>);

impl Turn {
    /// The turn to look at a profile folder, make it and mark it: a folder
    /// that another has made and not marked yet would be taken for somebody
    /// else's.
    ///
    /// None when it did not come within `TURN`, or Windows gives no such
    /// mutex. The look goes on without: the mark still lets one session have
    /// a folder, and the worst is that one just made, and not marked yet, is
    /// taken for somebody else's. A spare is then passed over, and the first
    /// folder is `invalid_config` for that one `open`.
    pub(crate) fn at_a_profile() -> Option<Self> {
        Self::wait("profile-folder")
    }

    /// The turn to look for running copies of the program at `path` and to
    /// start one. Two that looked at the same moment would each find none,
    /// and an app that allows one copy hands the second start to the first
    /// with nobody told. By its file name, as copies are told (`same_program`).
    /// None as above, and the start goes on without.
    pub(crate) fn to_start(path: &str) -> Option<Self> {
        let file = Path::new(path).file_name()?;
        let file = file.to_string_lossy().to_lowercase();
        let file: String = file.chars().take(NAME_CHARS).collect();
        Self::wait(&format!("start-{file}"))
    }

    fn wait(what: &str) -> Option<Self> {
        let name = HSTRING::from(format!("Local\\offhand-{what}"));
        // SAFETY: the name ends in a zero and outlives the call, no security
        // attributes are given, as the call allows, and the handle it gives
        // is closed once, by what holds it from here on.
        let turn = unsafe { Owned::new(CreateMutexW(None, false, &name).ok()?) };
        // SAFETY: the handle is the open one of the mutex.
        let came = unsafe { WaitForSingleObject(*turn, TURN.as_millis() as u32) };
        // Abandoned: the thread whose turn it was has ended in it.
        (came == WAIT_OBJECT_0 || came == WAIT_ABANDONED).then_some(Self(turn))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and this thread has the mutex: `wait`
        // gave it, and a raw handle keeps a `Turn` on its thread.
        _ = unsafe { ReleaseMutex(*self.0) };
    }
}
