//! The person's side of a test of posted input: a thread on their desktop
//! that reads their window in front, the window that has their keyboard and
//! where their pointer is, from before a desktop is made until after it is
//! gone. Part of `own_input`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
};

/// The person's window in front and the window that has their keyboard.
fn persons() -> (usize, usize) {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the first call takes no argument; the pointer is to `info`,
    // which says its own size and which the second call fills for the
    // thread that has the keyboard.
    unsafe {
        let front = GetForegroundWindow();
        _ = GetGUIThreadInfo(0, &raw mut info);
        (front.0 as usize, info.hwndFocus.0 as usize)
    }
}

/// Where the person's pointer is, and Windows' stamp of their last input.
fn pointer() -> ((i32, i32), u32) {
    let mut at = POINT::default();
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: each pointer is to a local the call fills, and `last` says
    // its own size.
    unsafe {
        _ = GetCursorPos(&raw mut at);
        _ = GetLastInputInfo(&raw mut last);
    }
    ((at.x, at.y), last.dwTime)
}

/// A thread on the person's desktop that reads `persons` every 3 ms.
pub struct Watched {
    stop: Arc<AtomicBool>,
    seen: JoinHandle<Seen>,
}

struct Seen {
    looks: u32,
    /// Each different answer of `persons`, in order.
    persons: Vec<(usize, usize)>,
    /// How often the pointer moved with no new stamp of an input. A program
    /// that sets the pointer's place is taken to stamp none: no test may move
    /// the person's pointer to see it.
    moved: u32,
}

pub fn watch() -> Watched {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    // A thread started here is on the person's desktop (see `own_desk`).
    let seen = spawn(move || {
        let mut seen = Seen {
            looks: 0,
            persons: vec![persons()],
            moved: 0,
        };
        let ((mut at, mut stamp), mut input) = (pointer(), Instant::now());
        while !stopped.load(Ordering::Relaxed) {
            let now = persons();
            seen.looks += 1;
            if seen.persons.last() != Some(&now) {
                seen.persons.push(now);
            }
            let (now, stamped) = pointer();
            if stamped != stamp {
                (stamp, input) = (stamped, Instant::now());
            }
            if now != at && input.elapsed() > Duration::from_millis(100) {
                seen.moved += 1;
            }
            at = now;
            sleep(Duration::from_millis(3));
        }
        seen
    });
    Watched { stop, seen }
}

impl Watched {
    /// Ends the thread. Gives how often it looked, and holds that what it
    /// saw never changed and that nothing but the person moved the pointer.
    pub fn same_throughout(self) -> u32 {
        self.stop.store(true, Ordering::Relaxed);
        let seen = self.seen.join().expect("the watch ends");
        assert_eq!(
            seen.moved, 0,
            "the person's pointer moved with no input of theirs"
        );
        assert_eq!(
            seen.persons.len(),
            1,
            "the person's window in front or keyboard focus changed (window, focus): {:?}",
            seen.persons
        );
        seen.looks
    }
}
