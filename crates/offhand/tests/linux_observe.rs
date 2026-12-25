//! Runs the built binary with `observe` on a real X server and a real
//! accessibility bus. Ignored by default; run under a private virtual
//! server with a session bus and a runtime directory of their own, so that
//! nothing shows on a desktop and no bus of a desktop is asked
//! (`crates/linux/src/platform_tests.rs` says why the directory matters):
//! `env XDG_RUNTIME_DIR="$(mktemp -d)" GSETTINGS_BACKEND=memory xvfb-run -a
//! dbus-run-session -- cargo test -p offhand --test linux_observe --
//! --ignored --nocapture`.
//! It needs `openbox`, `gtk3-demo` and the accessibility bus (Debian:
//! `openbox`, `gtk-3-examples`, `at-spi2-core`, `dbus`).
//!
//! The test starts a window manager and one GTK demo window, and stops both
//! by the process ids it started them under. The demo is told to use X11
//! only, so it opens on the display `DISPLAY` names and never on a Wayland
//! desktop. The window is read and nothing is done to it.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;

const PATIENCE: Duration = Duration::from_secs(20);
const DEMO: &str = "gtk3-demo";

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

/// What `offhand <args>` prints with the defaults for settings, when it
/// ends with 0. `bus` is where it is told the accessibility bus is.
fn offhand(args: &[&str], bus: Option<&str>) -> Result<String, String> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let mut command = Command::new(env!("CARGO_BIN_EXE_offhand"));
    command.args(args).arg("--config").arg(config);
    if let Some(bus) = bus {
        command.env("AT_SPI_BUS_ADDRESS", bus);
    }
    let output = command.output().expect("the offhand binary runs");
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(printed)
    } else {
        Err(printed)
    }
}

fn json(printed: &str) -> Value {
    serde_json::from_str(printed).expect("one JSON object")
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display and reads the demo's window"]
fn the_binary_reads_the_demo_window_by_its_app_and_by_its_handle() {
    // On a display that has a window manager already, this one ends itself.
    let _window_manager = start("openbox");
    let managed = wait_for(|| offhand(&["windows"], None).ok());
    managed.expect("offhand lists the windows once a window manager runs");
    let _demo = start(DEMO);

    // A window is listed a moment before its app says what is in it, and
    // the app may go on filling it: two reads in a row with one mark.
    let by_app = ["observe", "--app", DEMO];
    let mark_of = |text: String| text.lines().next().map(str::to_owned);
    let read = wait_for(|| {
        let first = offhand(&by_app, None).ok().and_then(mark_of)?;
        let second = offhand(&by_app, None).ok().and_then(mark_of)?;
        (first == second).then_some(first)
    });
    read.expect("offhand reads the demo's window");
    let windows = json(&offhand(&["windows", "--json"], None).expect("the windows"));
    let windows = windows["data"]["windows"].as_array().expect("a list");
    let window = windows.iter().find(|window| window["app"] == DEMO);
    let window = window.expect("the demo's window is listed");
    let (handle, title) = (window["handle"].to_string(), &window["title"]);

    let text = offhand(&by_app, None).expect("the window is read by its app");
    let lines: Vec<&str> = text.lines().collect();
    let mark = lines[0].strip_prefix("snapshot ").expect("the mark");
    let head = format!("window {handle} \"{DEMO}\" {title}");
    assert!(lines[1].starts_with(&head), "{} is not {head}", lines[1]);
    assert_eq!(lines[2], format!("#1 window {title}"));
    let buttons = lines.iter().filter(|line| line.contains(" button "));
    assert!(buttons.count() > 0, "{text}");
    // The same window read the same way has the same mark, in another
    // process too. The rest of the text is not held to be the same: which
    // element has the keyboard may change between two reads.
    let by_handle = offhand(&["observe", "--window", &handle], None);
    let by_handle = by_handle.expect("the window is read by its handle");
    let again: Vec<&str> = by_handle.lines().take(2).collect();
    assert_eq!(again[0], lines[0], "the mark");
    assert!(again[1].starts_with(&head), "{} is not {head}", again[1]);

    let printed = json(&offhand(&[&by_app[..], &["--json"]].concat(), None).expect("JSON"));
    assert_eq!(printed["command"], "observe");
    assert_eq!(printed["ok"], true);
    assert_eq!(printed["data"]["mark"], mark);
    let elements = printed["data"]["snapshot"]["elements"].as_array();
    let elements = elements.expect("the elements");
    let frame = &elements[0];
    assert_eq!(frame["role"], "window");
    assert_eq!(&frame["name"], title);
    assert!(frame["bounds"]["width"].as_u64() > Some(0), "{frame}");

    let acted_on = offhand(&[&by_app[..], &["--interactive"]].concat(), None);
    let acted_on = acted_on.expect("the elements that can be acted on");
    let acted_on = acted_on.lines().count();
    // Not held to the lines of the whole read, which has one for each row of
    // a table where this has one for each cell.
    assert!(acted_on > 2 && acted_on - 2 < elements.len(), "{acted_on}");
    println!(
        "RAN: offhand observe --app {DEMO}: {}, {} elements, {} with --interactive",
        lines[1],
        elements.len(),
        acted_on - 2
    );

    // A bus on another computer is not asked, and nothing else is tried.
    let remote = Some("tcp:host=127.0.0.1,port=9");
    let refused = offhand(&[&by_app[..], &["--json"]].concat(), remote);
    let refused = json(&refused.expect_err("a bus that is not local"));
    assert_eq!(refused["error"]["code"], "unsupported", "{refused}");
    let said = refused["error"]["message"].as_str().expect("a message");
    assert!(said.contains("offhand uses local buses only"), "{said}");
    println!("RAN: with AT_SPI_BUS_ADDRESS on another computer: {said}");
}
