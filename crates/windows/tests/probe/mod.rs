//! A probe for issue #211, not for merging: what a desktop test was doing
//! when it failed or was killed. Each step goes to stderr, which nothing
//! buffers, with the process that took it and the seconds since its first.

use std::io::Write;
use std::sync::OnceLock;
use std::time::Instant;

use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
};

static BEGAN: OnceLock<Instant> = OnceLock::new();

pub fn step(what: &str) {
    let at = BEGAN.get_or_init(Instant::now).elapsed().as_secs_f64();
    // In one write, so that the steps of two processes do not run together.
    let line = format!("STEP [{}] {at:8.3}s {what}\n", std::process::id());
    _ = std::io::stderr().write_all(line.as_bytes());
}

/// The person's window in front, as a thread on their desktop finds it: a
/// thread started here is on it, whichever desktop the test's thread is on.
pub fn front() -> String {
    let asked = std::thread::spawn(|| {
        let (mut class, mut title, mut process) = ([0_u16; 128], [0_u16; 128], 0_u32);
        // SAFETY: the first call takes no argument, and each of the others
        // fills a local of this thread, whose length it is given.
        let window = unsafe {
            let window = GetForegroundWindow();
            GetClassNameW(window, &mut class);
            GetWindowTextW(window, &mut title);
            GetWindowThreadProcessId(window, Some(&raw mut process));
            window
        };
        let text = |of: &[u16]| {
            let end = of.iter().position(|unit| *unit == 0).unwrap_or(of.len());
            String::from_utf16_lossy(&of[..end])
        };
        format!(
            "{:#x} of class {:?} titled {:?} of process {process}",
            window.0 as usize,
            text(&class),
            text(&title)
        )
    });
    asked.join().unwrap_or_else(|_| "not asked".to_owned())
}
