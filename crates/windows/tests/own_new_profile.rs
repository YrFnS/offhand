//! What the first start of the agent's own browser puts into its new
//! profile: nothing of the person's. Ignored by default, by hand
//! `cargo test -p offhand-windows --test own_new_profile -- --ignored --nocapture`.
//!
//! It makes a desktop, starts Edge on it and nowhere else with the flags
//! offhand starts its browser with, on a new profile in a temporary folder
//! and on an empty page, ends it, and counts the addresses in the history
//! file. It prints that number and no address. An account of Windows with
//! no Internet Explorer history passes with any flags.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::thread::sleep;
use std::time::Duration;

use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, edge, outlived};
use own_desk::wait_for;

/// Edge 159 had copied the history well before this.
const STARTED: Duration = Duration::from_secs(15);

#[test]
#[ignore = "opens Edge on a desktop of its own: run by hand"]
fn a_new_profile_takes_no_history_from_the_person() {
    let platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has a desktop").to_owned();
    let folder = std::env::temp_dir().join(format!("offhand-new-profile-{}", std::process::id()));
    let job = Job::new();
    let started = edge(&job, &desktop, &folder, "about:blank");
    sleep(STARTED);
    job.end();
    let left = outlived(&folder);
    let history = wait_for(|| std::fs::read(folder.join(r"profile\Default\History")).ok());
    _ = wait_for(|| std::fs::remove_dir_all(&folder).ok());
    started.expect("Edge starts on the desktop of its own");
    assert_eq!(left, Some(0), "no Edge of the test is left");
    let history = history.expect("Edge made a history file");
    let addresses = history.windows(3).filter(|bytes| bytes == b"://").count();
    println!("RAN: {addresses} addresses in {} bytes", history.len());
    assert_eq!(addresses, 0, "addresses in a history of no visit");
}
