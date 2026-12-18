//! The apps and the displays of the real desktop. Ignored by default; run
//! by hand with
//! `cargo test -p offhand-windows --test lists -- --ignored --nocapture`.
//!
//! A listing of apps holds the names of the programs the person has open,
//! so the only app whose name is read into a message or printed here is a
//! Character Map the test started itself, found by its process id. Of the
//! rest only counts are printed. A display is captured to compare its
//! rectangle alone: its pixels are neither kept, written nor printed. No
//! input is posted, the clipboard is not touched, and the only process
//! stopped is the Character Map the test started.

#![cfg(windows)]

use std::collections::HashSet;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::{App, CaptureTarget, Platform};
use offhand_windows::WindowsPlatform;
use windows::Win32::UI::HiDpi::GetDpiForSystem;

const PATIENCE: Duration = Duration::from_secs(10);

/// A Character Map this test started, stopped when the test ends, however
/// it ends.
struct CharacterMap(Child);

impl Drop for CharacterMap {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// Asks again until `ask` answers or patience runs out.
fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

fn apps(platform: &mut WindowsPlatform) -> Vec<App> {
    platform.apps().expect("the running apps can be listed")
}

/// The apps and the app name of every listed window, from two listings
/// between which no window opened or closed, as far as their counts show.
fn settled(platform: &mut WindowsPlatform) -> Option<(Vec<App>, Vec<String>)> {
    wait_for(|| {
        let apps = apps(platform);
        let windows = platform.windows().expect("the open windows can be listed");
        let counted: usize = apps.iter().map(|app| app.windows).sum();
        let names = windows.into_iter().map(|window| window.app).collect();
        (counted == Vec::len(&names)).then_some((apps, names))
    })
}

#[test]
#[ignore = "starts Character Map on the real desktop and lists the running apps"]
fn character_map_is_listed_as_one_app_with_one_window() {
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    let started = Command::new("charmap.exe").spawn();
    let character_map = CharacterMap(started.expect("Windows ships Character Map"));
    let pid = character_map.0.id();
    let own =
        |platform: &mut WindowsPlatform| apps(platform).into_iter().find(|app| app.pid == pid);
    let app = wait_for(|| own(&mut platform));
    let app = app.expect("the Character Map this test started is listed by its process id");
    assert!(app.name.eq_ignore_ascii_case("charmap"), "its name");
    assert_eq!(app.windows, 1);
    println!(
        "RAN: the Character Map this test started is listed as {:?} pid {} windows {}",
        app.name, app.pid, app.windows
    );

    // The whole listing, by its counts alone.
    if let Some((apps, window_apps)) = settled(&mut platform) {
        assert!(apps.iter().all(|app| app.windows > 0));
        let pids: HashSet<u32> = apps.iter().map(|app| app.pid).collect();
        assert_eq!(pids.len(), apps.len(), "a process is listed twice");
        // `--app` takes the name a window is listed under, so the names
        // of the apps are those names, and no other.
        let of_apps: HashSet<&str> = apps.iter().map(|app| app.name.as_str()).collect();
        let of_windows: HashSet<&str> = window_apps.iter().map(String::as_str).collect();
        assert!(of_apps == of_windows, "an app name is not a window's");
        // The windows `--app` would find under Character Map's name are
        // the ones counted for the apps of that name.
        let named = |name: &str| name == app.name;
        let counted: usize = apps
            .iter()
            .filter(|other| named(&other.name))
            .map(|other| other.windows)
            .sum();
        let found = window_apps.iter().filter(|name| named(name)).count();
        assert_eq!(counted, found);
        println!(
            "RAN: {} apps are listed for {} windows: each has a window, no process is listed \
             twice, and the {} app names are the names the windows are listed under",
            apps.len(),
            window_apps.len(),
            of_apps.len()
        );
    } else {
        println!(
            "NOT VERIFIED: the counts of the whole listing: windows kept opening or closing \
             between the listing of apps and the listing of windows"
        );
    }

    drop(character_map);
    let gone = wait_for(|| own(&mut platform).is_none().then_some(()));
    assert!(gone.is_some(), "a stopped app is still listed");
    println!("RAN: once stopped, it is no longer listed");
}

#[test]
#[ignore = "lists the displays of the real desktop and captures each to compare its rectangle"]
fn displays_are_numbered_as_a_capture_numbers_them() {
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    let displays = platform.displays().unwrap();
    assert!(!displays.is_empty());
    for (place, display) in displays.iter().enumerate() {
        assert_eq!(display.number as usize, place + 1);
        // Only the rectangle is looked at; the pixels are dropped here.
        let captured = platform.capture(CaptureTarget::Display(display.number));
        assert_eq!(captured.unwrap().bounds, display.bounds);
        assert!(display.scale_percent >= 100, "{}", display.scale_percent);
        let bounds = display.bounds;
        println!(
            "RAN: display {} is listed at {},{} {}x{} scale {}% primary {}, and a capture of \
             that number shows the same rectangle",
            display.number,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            display.scale_percent,
            display.primary
        );
    }

    // The display Windows calls primary is the one the numbers start at.
    let primary: Vec<u32> = displays
        .iter()
        .filter(|display| display.primary)
        .map(|display| display.number)
        .collect();
    assert_eq!(primary, [1]);
    let main = displays[0].bounds;
    assert_eq!((main.x, main.y), (0, 0));
    println!("RAN: Windows calls one display primary, number 1, which starts at 0,0");

    let after = displays.len() as u32 + 1;
    let absent = platform.capture(CaptureTarget::Display(after)).unwrap_err();
    assert_eq!(absent.code, ErrorCode::StaleRef);
    println!("RAN: no capture takes the number {after}, one past the last listed");

    // What Windows says the scale of the main display was when the person
    // signed in, read another way.
    // SAFETY: the call takes no argument.
    let system = (unsafe { GetDpiForSystem() } * 100 + 48) / 96;
    let listed = displays[0].scale_percent;
    if system == listed {
        println!("RAN: the scale of display 1 is the system's own, {system}%");
    } else {
        println!(
            "NOT VERIFIED: the scale of display 1 is listed as {listed}% and the system's own \
             is {system}%; they differ when the scale was changed since sign-in"
        );
    }
    if displays.len() == 1 {
        println!("NOT VERIFIED: the order of several displays: this computer has one");
    }
    if displays.iter().all(|display| display.scale_percent == 100) {
        println!("NOT VERIFIED: a scale other than 100%: no display here has one");
    }
}
