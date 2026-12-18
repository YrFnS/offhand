//! Runs the built binary with `windows`, `apps` and `displays` on a real X
//! server. Ignored by default; run under a private virtual server, so that
//! nothing shows on a desktop:
//! `xvfb-run -a cargo test -p offhand --test linux_lists -- --ignored --nocapture`.
//! It needs `openbox` and `gtk3-demo` (Debian: `openbox`, `gtk-3-examples`).
//!
//! The test starts a window manager and one GTK demo window, and stops both
//! by the process ids it started them under. The demo is told to use X11
//! only, so it opens on the display `DISPLAY` names and never on a Wayland
//! desktop. Nothing is done to the window.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;

const PATIENCE: Duration = Duration::from_secs(20);
const DEMO: &str = "gtk3-demo";

/// Set where the display is a virtual X server with openbox, as in CI:
/// what that pair gives, the keyboard for the demo window, must then be
/// seen, and the test fails where it would print `NOT VERIFIED`.
const REQUIRED: &str = "OFFHAND_REQUIRE_DISPLAY";

fn required() -> bool {
    std::env::var_os(REQUIRED).is_some()
}

/// A program this test started, stopped when the test ends, however it
/// ends.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn start(program: &str) -> Started {
    let started = Command::new(program)
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(started.unwrap_or_else(|error| panic!("{program} starts: {error}")))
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

/// What `offhand <command>` prints, with the defaults for settings, and
/// whether it ended with 0.
fn offhand(command: &str, json: bool) -> (bool, String) {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .arg(command)
        .args(json.then_some("--json"))
        .arg("--config")
        .arg(config)
        .output()
        .expect("the offhand binary runs");
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    (output.status.success(), printed)
}

/// The list `offhand <command> --json` prints under the command's name.
fn listed(command: &str) -> Option<Vec<Value>> {
    let (worked, printed) = offhand(command, true);
    let printed: Value = serde_json::from_str(&printed).expect("one JSON object");
    assert_eq!(printed["command"], command);
    assert_eq!(printed["ok"], worked, "{printed}");
    worked.then(|| printed["data"][command].as_array().expect("a list").clone())
}

/// The lines `offhand <command>` prints as text.
fn lines(command: &str) -> Vec<String> {
    let (worked, printed) = offhand(command, false);
    assert!(worked, "{command}");
    printed.lines().map(str::to_owned).collect()
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display"]
fn the_binary_lists_the_demo_window_its_app_and_the_display() {
    // On a display that has a window manager already, this one ends itself.
    let _window_manager = start("openbox");
    let managed = wait_for(|| listed("windows"));
    managed.expect("offhand lists the windows once a window manager runs");

    let demo = start(DEMO);
    let pid = demo.0.id();
    let own = || {
        let mut apps = listed("apps")?.into_iter();
        apps.find(|app| app["pid"] == pid)
    };
    let app = wait_for(own).expect("the demo this test started is listed by its process id");
    assert_eq!(app["name"], DEMO);
    assert_eq!(app["windows"], 1);
    let line = format!("\"{DEMO}\" pid {pid} windows 1");
    assert!(lines("apps").contains(&line), "{line}");
    println!("RAN: offhand apps: {line}");

    let windows = listed("windows").expect("the windows are listed");
    let demos: Vec<&Value> = windows
        .iter()
        .filter(|window| window["app"] == DEMO)
        .collect();
    let [window] = demos[..] else {
        panic!("one window is listed under {DEMO:?}, not {}", demos.len());
    };
    let (handle, title) = (
        &window["handle"],
        window["title"].as_str().expect("a title"),
    );
    assert!(handle.as_u64().is_some_and(|handle| handle > 0));
    assert!(!title.is_empty());
    let bounds = &window["bounds"];
    assert!(bounds["width"].as_u64() > Some(0) && bounds["height"].as_u64() > Some(0));
    let start = format!("{handle} \"{DEMO}\" \"{title}\"");
    let line = lines("windows")
        .into_iter()
        .find(|line| line.starts_with(&start));
    let line = line.unwrap_or_else(|| panic!("a line that starts with {start}"));
    println!("RAN: offhand windows: {line} (bounds {bounds})");
    // A window manager gives a new window the keyboard a moment after it
    // lists it.
    let has_keyboard = || {
        let mut windows = listed("windows")?.into_iter();
        let shown = windows.find(|window| &window["handle"] == handle)?;
        (shown["focused"] == true).then_some(())
    };
    if wait_for(has_keyboard).is_some() {
        println!("RAN: offhand windows marks the demo's window focused");
    } else {
        assert!(
            !required(),
            "the window manager did not give the demo the keyboard, and {REQUIRED} is set"
        );
        println!("NOT VERIFIED: focus: the window manager did not give the demo the keyboard");
    }

    let displays = listed("displays").expect("the displays are listed");
    let text = lines("displays");
    assert!(!displays.is_empty());
    assert_eq!(displays.len(), text.len());
    for (display, line) in displays.iter().zip(&text) {
        let bounds = &display["bounds"];
        assert!(bounds["width"].as_u64() > Some(0) && bounds["height"].as_u64() > Some(0));
        let main = if display["primary"] == true {
            " primary"
        } else {
            ""
        };
        let expected = format!(
            "{} {},{} {}x{} scale {}%{main}",
            display["number"],
            bounds["x"],
            bounds["y"],
            bounds["width"],
            bounds["height"],
            display["scale_percent"]
        );
        assert_eq!(line, &expected);
        println!("RAN: offhand displays: {line}");
    }
    assert_eq!(displays[0]["number"], 1);

    drop(demo);
    let gone = wait_for(|| own().is_none().then_some(()));
    assert!(gone.is_some(), "a stopped app is still listed");
    println!("RAN: once stopped, the demo is no longer listed");
}
