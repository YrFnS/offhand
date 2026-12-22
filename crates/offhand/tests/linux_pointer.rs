//! Runs the built binary with `act --mode drive` on a real X server and
//! checks that `drive.pointer_speed` makes a `move` travel: the platform
//! says where the pointer is (`Platform::pointer`), so core eases from
//! there. Ignored by default; run under a private virtual server with a
//! session bus and a runtime directory of their own, so that nothing shows
//! on a desktop and no bus of a desktop is asked
//! (`crates/linux/src/platform_tests.rs` says why the directory matters):
//! `env XDG_RUNTIME_DIR="$(mktemp -d)" GSETTINGS_BACKEND=memory xvfb-run -a
//! dbus-run-session -- cargo test -p offhand --test linux_pointer --
//! --ignored --nocapture`.
//! It needs `openbox`, `python3` with PyGObject and GTK 3 and the
//! accessibility bus (Debian: `openbox`, `python3-gi`, `gir1.2-gtk-3.0`,
//! `at-spi2-core`, `dbus`).
//!
//! The window is a stand-in of ours (`fixtures/pointer_window.py`): one
//! button that fills it, and a log of the pointer positions its own
//! connection to the server was told of. That connection is the second
//! one that sees the pointer; offhand's is the first.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;

const PATIENCE: Duration = Duration::from_secs(20);
const TITLE: &str = "Offhand pointer stand-in";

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

/// What `offhand <args>` prints under the config `config`, ended or not.
fn offhand(config: &str, args: &[&str]) -> (bool, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .arg("--config")
        .arg(fixture(config))
        // The list of agents is in the home folder: not in the person's.
        .env("HOME", env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("the offhand binary runs");
    let printed = String::from_utf8_lossy(&output.stdout);
    let json = serde_json::from_str(&printed).unwrap_or(Value::Null);
    (output.status.success(), json)
}

/// The window's handle and mark, and the id of each button with the
/// middle of it.
struct Read {
    handle: String,
    mark: String,
    left: (u64, (i64, i64)),
    right: (u64, (i64, i64)),
}

fn observe() -> Option<Read> {
    let (ok, printed) = offhand("empty.toml", &["observe", "--title", TITLE, "--json"]);
    let data = &printed["data"];
    let elements = data["snapshot"]["elements"].as_array()?;
    let button = |name: &str| {
        let one = elements
            .iter()
            .find(|one| one["role"] == "button" && one["name"] == name)?;
        let at = |key: &str, size: &str| {
            Some(one["bounds"][key].as_i64()? + one["bounds"][size].as_i64()? / 2)
        };
        Some((one["id"].as_u64()?, (at("x", "width")?, at("y", "height")?)))
    };
    let (mark, handle) = (data["mark"].as_str()?, &data["window"]["handle"]);
    let read = Read {
        handle: handle.to_string(),
        mark: mark.to_owned(),
        left: button("Left")?,
        right: button("Right")?,
    };
    ok.then_some(read)
}

/// The positions the window was told of while `line` ran under `config`,
/// in the order they came; the batch must have run its one line to the
/// end.
fn travel(config: &str, log: &Path, line: &str) -> Vec<(i32, i32)> {
    let Read { handle, mark, .. } = observe().expect("offhand reads the window");
    fs::write(log, "").expect("the log is emptied");
    let args = [
        "act",
        "--mode",
        "drive",
        "--window",
        &handle,
        "--snapshot",
        &mark,
        "--json",
        line,
    ];
    let (ok, printed) = offhand(config, &args);
    assert!(ok, "{printed}");
    // A pause for the person's own input is a stop: the eased steps are
    // offhand's own, announced events, and must not cause one.
    assert_eq!(printed["data"]["stopped"], Value::Null, "{printed}");
    assert_eq!(printed["data"]["done"], 1, "{printed}");
    sleep(Duration::from_millis(400));
    let seen = fs::read_to_string(log).expect("the log reads");
    let at = |word: Option<&str>| word.and_then(|word| word.parse().ok()).expect("a number");
    seen.lines()
        .map(|row| {
            let mut words = row.split(' ');
            (at(words.next()), at(words.next()))
        })
        .collect()
}

#[test]
#[ignore = "starts a window manager and a GTK stand-in on the X display and drives its window"]
fn a_move_travels_with_a_speed_and_jumps_without_one() {
    let log =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pointer-{}.log", std::process::id()));
    let _window_manager = start("openbox", &[]);
    let managed =
        wait_for(|| Some(offhand("empty.toml", &["windows", "--json"]).0).filter(|ok| *ok));
    managed.expect("offhand lists the windows once a window manager runs");
    // Where the accessibility bus has no registry yet, as on a desktop of
    // another kind, one is started; where one runs, the second ends at once.
    let registry = [
        "/usr/lib/at-spi2-registryd",
        "/usr/libexec/at-spi2-registryd",
    ]
    .into_iter()
    .find(|path| Path::new(path).exists())
    .map(|path| start(path, &[]));
    let _window = start("python3", &[&fixture("pointer_window.py"), &log]);
    let read = wait_for(observe).expect("offhand reads the stand-in window");
    let (start, target) = (
        format!("move #{}", read.left.0),
        format!("move #{}", read.right.0),
    );

    // Eased: from the left button, more than one position on the way, and
    // the last on the middle of the right one.
    // GTK repeats the position it last saw when a widget changes state, so
    // the place the pointer started from is left out of what is counted.
    let from = to_i32(read.left.1);
    let first = travel("empty.toml", &log, &start);
    assert_eq!(first.last(), Some(&from), "no speed: the jump");
    let on_the_way = |mut seen: Vec<(i32, i32)>| {
        seen.retain(|at| *at != from);
        seen
    };
    let eased = on_the_way(travel("pointer_eased.toml", &log, &target));
    assert!(eased.len() > 2, "{eased:?}");
    let last = *eased.last().expect("a position");
    assert_eq!(last, to_i32(read.right.1), "{eased:?}");
    println!(
        "RAN: offhand act --mode drive \"{target}\" with drive.pointer_speed = 1000: {} positions, the last {last:?}",
        eased.len()
    );

    // Not eased: the same line from the same place is one jump.
    travel("empty.toml", &log, &start);
    let jumped = on_the_way(travel("empty.toml", &log, &target));
    assert_eq!(jumped, [last], "pointer_speed 0: one jump");
    println!("RAN: the same line with drive.pointer_speed = 0: one position, {last:?}");
    drop(registry);
}

fn to_i32((x, y): (i64, i64)) -> (i32, i32) {
    (
        i32::try_from(x).expect("fits"),
        i32::try_from(y).expect("fits"),
    )
}
