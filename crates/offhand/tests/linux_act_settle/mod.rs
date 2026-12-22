//! The setting `drive.type_settle_millis` reaches the Linux platform. A
//! part of `linux_act`, which says how its tests run and what they need.
//!
//! A batch that ends on a lent key waits until that key's settle time is
//! over, so a run with a settings file that sets three seconds takes that
//! long, and one with the default, a fifth of a second, does not.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{DEMO, drive_when_in_front, first, observe, offhand, start, turn, wait_for};

/// The settle time that `fixtures/slow_settle.toml` sets.
const SETTLE: Duration = Duration::from_secs(3);

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display and drives its window"]
fn a_batch_that_ends_on_a_lent_key_waits_the_settle_time_of_the_settings_file() {
    let _turn = turn();
    let _window_manager = start("openbox", &[]);
    let managed = wait_for(|| offhand(&["windows"]).ok());
    managed.expect("offhand lists the windows once a window manager runs");
    let _entries = start(DEMO, &["--run=entry_buffer"]);
    let title = "Entry Buffer";
    let shows = |one: &Value| one["role"] == "field" && one["state"]["password"] == false;
    // Once a click ran, the window is in front and its field has the
    // keyboard.
    drive_when_in_front(title, |read| format!("click #{}", first(read, shows)));

    // No key of the server's US layout gives `é`, so it is typed on a lent
    // key, and the run ends once that key was given back.
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let took = wait_for(|| {
        let read = observe(title)?;
        let began = Instant::now();
        let ran = Command::new(env!("CARGO_BIN_EXE_offhand"))
            .args(["act", "--mode", "drive", "--window", &read.handle])
            .args(["--snapshot", &read.mark, "type \"é\"", "--config"])
            .arg(fixtures.join("slow_settle.toml"))
            // The list of agents is in the home folder: not in the person's.
            .env("HOME", env!("CARGO_TARGET_TMPDIR"))
            .output()
            .expect("the offhand binary runs");
        ran.status.success().then(|| began.elapsed())
    });
    let took = took.expect("the line ran");
    assert!(took >= SETTLE, "the run took {took:?}");
    println!(
        "RAN: offhand act --mode drive \"type \\\"é\\\"\" with drive.type_settle_millis = 3000 on \
         {DEMO} entry_buffer took {took:?}"
    );
}
