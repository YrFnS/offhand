//! What an app sees of the presses of a `click` line in drive mode: how long
//! the button stays down, by default and with a settings file that sets it
//! (`drive.button_down_millis`), and how far apart the two presses of a
//! double click are. A part of `linux_act`, which says how its tests run and
//! what they need; this one needs `python3` with PyGObject and GTK 3 too.
//!
//! The witness is the app: `fixtures/presses.py` writes down the X server's
//! time of each press and release its button gets, what GTK takes for a
//! double click, and the longest time GTK lets pass between the two presses
//! of one.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::{drive, drive_when_in_front, first, observe, offhand, settled, start, turn, wait_for};

const TITLE: &str = "Offhand Presses";

/// What the app wrote down, once it has `lines` lines: each with what it is
/// and its number.
fn seen(file: &Path, lines: usize) -> Vec<(String, u64)> {
    let read = || {
        let text = fs::read_to_string(file).ok()?;
        let all: Vec<(String, u64)> = text
            .lines()
            .filter_map(|line| line.split_once(' '))
            .filter_map(|(what, time)| Some((what.to_owned(), time.parse().ok()?)))
            .collect();
        (all.len() >= lines).then_some(all)
    };
    let all = wait_for(&read);
    all.unwrap_or_else(|| panic!("the app wrote {lines} lines; it wrote {:?}", read()))
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and drives its window"]
fn a_button_stays_down_as_long_as_is_set_and_a_double_click_is_one_for_the_app() {
    let _turn = turn();
    let _window_manager = start("openbox", &[]);
    let managed = wait_for(|| offhand(&["windows"]).ok());
    managed.expect("offhand lists the windows once a window manager runs");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("presses.txt");
    _ = fs::remove_file(&file);
    let (app, kept) = (fixtures.join("presses.py"), file.to_str().expect("a path"));
    let _app = start("python3", &[app.to_str().expect("a path"), TITLE, kept]);
    let limit = seen(&file, 1)[0].1;
    let twice = |one: &Value| one["role"] == "button" && one["name"] == "Twice";
    let listed = wait_for(|| observe(TITLE)?.elements.iter().any(twice).then_some(()));
    listed.expect("offhand reads the button of the app");

    // One click with the defaults. Once it ran, the window is in front.
    drive_when_in_front(TITLE, |read| format!("click #{}", first(read, twice)));
    let all = seen(&file, 3);
    let [.., (press, down), (release, up)] = all.as_slice() else {
        panic!("a press and a release: {all:?}");
    };
    assert_eq!((press.as_str(), release.as_str()), ("press", "release"));
    let held = up - down;
    assert!(held >= 30, "the button was down for {held} ms: {all:?}");

    // One with a settings file that keeps the button down for longer.
    let read = settled(TITLE);
    let line = format!("click #{}", first(&read, twice));
    let ran = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["act", "--mode", "drive", "--window", &read.handle])
        .args(["--snapshot", &read.mark, &line, "--config"])
        .arg(fixtures.join("held_button.toml"))
        // The list of agents is in the home folder: not in the person's.
        .env("HOME", env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("the offhand binary runs");
    assert!(ran.status.success(), "{ran:?}");
    let before = all.len();
    let all = seen(&file, before + 2);
    let set = all[before + 1].1 - all[before].1;
    assert!(set >= 100, "the button was down for {set} ms: {all:?}");

    // A double click: GTK says whether the two presses were one for it.
    let read = settled(TITLE);
    let line = format!("click #{} double", first(&read, twice));
    assert_eq!(drive(&read, &line), Ok(1));
    // Two presses, the word that they are a double click, two releases.
    let before = all.len();
    let all = seen(&file, before + 5);
    let presses: Vec<u64> = all[before..]
        .iter()
        .filter(|(what, _)| what == "press")
        .map(|(_, time)| *time)
        .collect();
    let [first_press, second_press] = presses.as_slice() else {
        panic!("two presses: {all:?}");
    };
    let apart = second_press - first_press;
    let double = all[before..].iter().any(|(what, _)| what == "double");
    assert!(
        double,
        "GTK took the two presses for a double click: {all:?}"
    );
    assert!(apart < limit, "{apart} ms apart, of {limit}: {all:?}");
    println!(
        "RAN: offhand act --mode drive \"{line}\" on a GTK 3 button: its two presses came \
         {apart} ms apart by the server's time, of the {limit} ms GTK gives a double click; a \
         button stayed down for {held} ms by default and for {set} ms with \
         drive.button_down_millis = 100"
    );
}
