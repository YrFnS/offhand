//! Runs the built binary with `act --mode drive` on a real X server and
//! checks the question to the person at the machine from the outside: a
//! click on a button named with a risk word opens the question window, no
//! one answers it within `safety.confirm_millis`, and the line ends
//! `needs_confirm`, the app's own state says the button was not pressed, and
//! the window of the session keeps the front and the keyboard throughout.
//! Ignored by default; run under a private virtual server with a session bus
//! and a runtime directory of their own, so that nothing shows on a desktop
//! and no bus of a desktop is asked
//! (`crates/linux/src/platform_tests.rs` says why the directory matters):
//! `env XDG_RUNTIME_DIR="$(mktemp -d)" GSETTINGS_BACKEND=memory xvfb-run -a
//! dbus-run-session -- cargo test -p offhand --test linux_confirm --
//! --ignored --nocapture`.
//! It needs `openbox`, `python3` with PyGObject and GTK 3 and the
//! accessibility bus (Debian: `openbox`, `python3-gi`, `gir1.2-gtk-3.0`,
//! `at-spi2-core`, `dbus`).
//!
//! The window is a stand-in of ours (`fixtures/confirm_standin.py`). Under
//! a virtual server no person can click, so the only answer there is the
//! deadline's; what a person's click does is
//! `crates/linux/tests/dialog.rs`.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;

const PATIENCE: Duration = Duration::from_secs(20);
const TITLE: &str = "Offhand confirm stand-in";

/// A program this test started, stopped when the test ends, however it
/// ends.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn start(program: impl AsRef<Path>, arguments: &[&Path]) -> Started {
    let program = program.as_ref();
    let started = Command::new(program)
        .args(arguments)
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        // Without it GTK does not tell the accessibility bus of its window.
        .env_remove("NO_AT_BRIDGE")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(started.unwrap_or_else(|error| panic!("{program:?} starts: {error}")))
}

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

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn command(config: &str, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_offhand"));
    command.args(args).arg("--config").arg(fixture(config));
    // The list of agents is in the home folder: not in the person's.
    command.env("HOME", env!("CARGO_TARGET_TMPDIR"));
    command
}

/// What `offhand <args>` prints under the config `config`, ended or not.
fn offhand(config: &str, args: &[&str]) -> (bool, Value) {
    let output = command(config, args)
        .output()
        .expect("the offhand binary runs");
    let printed = String::from_utf8_lossy(&output.stdout);
    let json = serde_json::from_str(&printed).unwrap_or(Value::Null);
    (output.status.success(), json)
}

/// The app's own word of itself.
fn state(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// The window of the app is the one listed with `focused` set.
fn app_in_front() -> Option<bool> {
    let (_, printed) = offhand("empty.toml", &["windows", "--json"]);
    let windows = printed["data"]["windows"].as_array()?;
    let ours = windows.iter().find(|window| window["title"] == TITLE)?;
    Some(ours["focused"] == true)
}

#[test]
#[ignore = "starts a window manager and a GTK stand-in on the X display and drives its window"]
fn an_unanswered_question_ends_needs_confirm_and_the_session_keeps_the_front_and_the_keyboard() {
    let log =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("confirm-{}.json", std::process::id()));
    let _ = fs::remove_file(&log);
    let _window_manager = start("openbox", &[]);
    let managed =
        wait_for(|| Some(offhand("empty.toml", &["windows", "--json"]).0).filter(|ok| *ok));
    managed.expect("offhand lists the windows once a window manager runs");
    let registry = [
        "/usr/lib/at-spi2-registryd",
        "/usr/libexec/at-spi2-registryd",
    ]
    .into_iter()
    .find(|path| Path::new(path).exists())
    .map(|path| start(path, &[]));
    let _app = start(
        "python3",
        &[&fixture("confirm_standin.py"), Path::new(TITLE), &log],
    );
    wait_for(|| state(&log).filter(|state| state["focus"] == true))
        .expect("the stand-in window has the keyboard");

    let (ok, seen) = offhand("empty.toml", &["observe", "--title", TITLE, "--json"]);
    assert!(ok, "{seen}");
    let data = &seen["data"];
    let elements = data["snapshot"]["elements"].as_array().expect("elements");
    let delete = elements
        .iter()
        .find(|one| one["role"] == "button" && one["name"] == "Delete")
        .expect("the Delete button");
    let line = format!("click #{}", delete["id"]);
    let handle = data["window"]["handle"].to_string();
    let mark = data["mark"].as_str().expect("a mark");

    let began = Instant::now();
    let act = command(
        "confirm_short.toml",
        &[
            "act",
            "--mode",
            "drive",
            "--window",
            &handle,
            "--snapshot",
            mark,
            "--json",
            &line,
        ],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .expect("the offhand binary runs");
    // While the question is up, the stand-in still has the front.
    sleep(Duration::from_millis(600));
    let during = app_in_front();
    let output = act.wait_with_output().expect("the line ends");
    // The question stood for its whole deadline before it timed out.
    let waited = began.elapsed();
    assert!(waited >= Duration::from_millis(1500), "{waited:?}");
    let printed: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let text = printed.to_string();
    assert!(text.contains("needs_confirm"), "{text}");
    assert!(text.contains("Nobody at the machine answered"), "{text}");
    let after = state(&log).expect("the app's state");
    assert_eq!(after["delete"], 0, "the button was not pressed: {after}");
    assert_eq!(after["focus"], true, "the keyboard is still there: {after}");
    assert_eq!(after["focus_lost"], 0, "it was never taken: {after}");
    assert_eq!(
        during,
        Some(true),
        "the stand-in kept the front during the question"
    );
    assert_eq!(app_in_front(), Some(true), "and after it");
    println!(
        "RAN: offhand act --mode drive \"{line}\" (Delete) with safety.confirm_millis = 1500: needs_confirm, \"Nobody at the machine answered\", the app's delete count 0, the keyboard never lost, the window in front before, during and after"
    );
    drop(registry);
}
