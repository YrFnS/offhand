//! The person's side of a test of posted input: a thread on their desktop
//! that reads their window in front and the window that has their
//! keyboard, from before a desktop is made until after it is gone. Part of
//! `own_input`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::Duration;

use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo,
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

/// A thread on the person's desktop that reads `persons` every 3 ms.
pub struct Watched {
    stop: Arc<AtomicBool>,
    /// How often it looked, and each different answer it got, in order.
    seen: JoinHandle<(u32, Vec<(usize, usize)>)>,
}

pub fn watch() -> Watched {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    // A thread started here is on the person's desktop (see `own_desk`).
    let seen = spawn(move || {
        let (mut looks, mut seen) = (0, vec![persons()]);
        while !stopped.load(Ordering::Relaxed) {
            let now = persons();
            looks += 1;
            if seen.last() != Some(&now) {
                seen.push(now);
            }
            sleep(Duration::from_millis(3));
        }
        (looks, seen)
    });
    Watched { stop, seen }
}

impl Watched {
    /// Ends the thread. Gives how often it looked, and holds that what it
    /// saw never changed.
    pub fn same_throughout(self) -> u32 {
        self.stop.store(true, Ordering::Relaxed);
        let (looks, seen) = self.seen.join().expect("the watch ends");
        assert_eq!(
            seen.len(),
            1,
            "the person's window in front or keyboard focus changed (window, focus): {seen:?}"
        );
        looks
    }
}
