//! Several servers on one PC, each with a watch window of its own.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_watch_places -- --ignored --nocapture --test-threads=1`.
//!
//! The test starts copies of this test program, each with a desktop of its
//! own, as each server is a process of its own, and ends them by killing
//! them. One opens System Information on its desktop, so that its watch
//! window is a tall one; the others show an empty desktop. Their watch
//! windows are on the person's screen for a few seconds and are never
//! activated: the test holds the person's window in front to what it was,
//! so a person who changes windows while it runs fails it.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use offhand_core::config::Watch;
use offhand_core::platform::{OpenTarget, Platform};
use offhand_windows::WindowsPlatform;
use own_desk::{in_front, same_front, wait_for};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowRect, GetWindowThreadProcessId,
};
use windows::core::{PCWSTR, w};

/// Set for a copy of this test program: the app it opens, or nothing.
const APP: &str = "OFFHAND_TEST_OWN_WATCH_PLACES_APP";
const OTHER_HALF: &str = "a_copy_shows_its_watch_window_and_waits_to_be_killed";

#[test]
#[ignore = "a copy's half of the test below; alone it does nothing"]
fn a_copy_shows_its_watch_window_and_waits_to_be_killed() {
    let Ok(app) = std::env::var(APP) else {
        return;
    };
    let platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5));
    let mut platform = platform.expect("Windows makes a desktop and UI Automation starts");
    let shown = platform.show_own_desktop(&Watch::default());
    shown.expect("the watch window is made");
    if !app.is_empty() {
        let opened = platform.open(&OpenTarget::App(app), 10);
        opened.expect("the app opens on the desktop of its own");
    }
    println!("SHOWN");
    // Killed long before this ends.
    sleep(Duration::from_secs(60));
}

/// A copy of this test program that shows a watch window. Dropping it kills
/// the copy, and Windows then ends the app the copy opened.
struct Server {
    copy: Child,
    said: BufReader<ChildStdout>,
}

impl Server {
    fn start(app: &str) -> Self {
        let this_program = std::env::current_exe().expect("a test program knows its own path");
        let mut copy = Command::new(this_program)
            .args(["--ignored", "--exact", "--nocapture", OTHER_HALF])
            .env(APP, app)
            .stdout(Stdio::piped())
            .spawn()
            .expect("a test program can start a copy of itself");
        let said = BufReader::new(copy.stdout.take().expect("a piped stdout"));
        Self { copy, said }
    }

    /// Waits until the copy says that its watch window is shown.
    fn shown(mut self) -> Self {
        let mut lines = (&mut self.said).lines().map_while(Result::ok);
        // The test harness writes the test's name on the same line.
        assert!(
            lines.any(|line| line.ends_with("SHOWN")),
            "a copy showed none"
        );
        self
    }

    /// Where the copy's watch window is: left, top, right and bottom.
    fn place(&self) -> Option<[i32; 4]> {
        let (mut process, mut last) = (0_u32, None);
        loop {
            let class = w!("offhand watch window");
            // SAFETY: the class is a constant string that ends in a zero
            // and no title is asked for; the pointer is to a local.
            let window = unsafe { FindWindowExW(None, last, class, PCWSTR::null()) }.ok()?;
            // SAFETY: the pointer is to `process`, which the call fills.
            unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
            if process == self.copy.id() {
                let mut at = RECT::default();
                // SAFETY: the pointer is to `at`, which the call fills.
                unsafe { GetWindowRect(window, &raw mut at) }.ok()?;
                return Some([at.left, at.top, at.right, at.bottom]);
            }
            last = Some(window);
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        _ = self.copy.kill();
        _ = self.copy.wait();
    }
}

#[test]
#[ignore = "shows up to three watch windows on the real desktop for a few seconds"]
fn each_server_has_a_place_of_its_own_and_a_killed_one_leaves_it_to_the_next() {
    let before = in_front();
    // Both at once: neither has a place yet when the other looks for one.
    let (first, second) = (Server::start("System Information"), Server::start(""));
    let (first, second) = (first.shown(), second.shown());
    let tall = |at: &[i32; 4]| at[3] - at[1] > 100;
    let one = wait_for(|| first.place().filter(tall)).expect("System Information is drawn");
    let two = second.place().expect("the second server's watch window");
    println!("RAN: two servers at once, at {one:?} and {two:?}");
    let apart = one[2] <= two[0] || two[2] <= one[0] || one[3] <= two[1] || two[3] <= one[1];
    assert!(apart, "one watch window is over the other");
    same_front(before);

    drop(first);
    let third = Server::start("").shown();
    let three = third.place().expect("the third server's watch window");
    println!("RAN: the first was killed and a third started, at {three:?}");
    // The corner the watch windows grow from: the bottom right by default.
    assert_eq!(three[2..], one[2..], "the third has the place of the first");
    assert_eq!(second.place(), Some(two), "the second moved");
    same_front(before);
}
