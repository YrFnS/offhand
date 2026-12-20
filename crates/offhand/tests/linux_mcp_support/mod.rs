//! What the display tests of `offhand mcp` share: a private desktop's
//! parts (window manager, accessibility registry, the stand-in app), a
//! client that speaks MCP to the built binary, and a second X client.
//!
//! The server's answers are never the proof: a test reads the stand-in's own
//! state file, a second read of the window, or an X query.
// Each test binary that includes this module uses part of it.
#![allow(dead_code)]

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use serde_json::Value;

mod cli;
mod client;
#[allow(unused_imports)] // each test binary uses part of it
pub use cli::{Run, act, config, exec, observe, run};
pub use client::Mcp;

pub const PATIENCE: Duration = Duration::from_secs(20);

/// The tests take turns: each starts a window manager on the one display.
static TURN: Mutex<()> = Mutex::new(());

/// A client that stays on the display for as long as this test binary
/// runs. Xvfb resets when its last client leaves, and a client that
/// connects during the reset is dropped: between two tests, with the
/// first one's clients gone, a server that starts would be.
static KEEPER: OnceLock<Mutex<Child>> = OnceLock::new();

pub fn turn() -> MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    KEEPER.get_or_init(|| {
        let script = tests_dir().join("fixtures/xfake.py");
        let mut keeper = Command::new("python3")
            .arg(script)
            .arg("hold")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let out = keeper.stdout.take().expect("a piped stdout");
        let said = BufReader::new(out).lines().next();
        assert!(said.is_some(), "the keeper client is on the display");
        Mutex::new(keeper)
    });
    turn
}

pub fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// A program this test started, stopped when the test ends.
pub struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

pub fn start(program: &str, arguments: &[&str]) -> Started {
    let started = Command::new(program)
        .args(arguments)
        .env("GDK_BACKEND", "x11")
        // A GTK app registers on the accessibility bus unless told not to.
        .env_remove("NO_AT_BRIDGE")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(started.unwrap_or_else(|error| panic!("{program} starts: {error}")))
}

/// Asks again until `ask` answers or patience runs out.
pub fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(50));
    }
}

/// What `offhand <args>` prints when it ends with 0, with default settings.
fn offhand(args: &[&str]) -> Option<String> {
    let config = tests_dir().join("fixtures/empty.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .arg("--config")
        .arg(config)
        .output()
        .expect("the offhand binary runs");
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The window `title` as the CLI lists it: `(handle, width, height)`.
pub fn listed(title: &str) -> Option<(u64, u64, u64)> {
    let printed = offhand(&["windows", "--json"])?;
    let printed: Value = serde_json::from_str(&printed).ok()?;
    let found = printed["data"]["windows"]
        .as_array()?
        .iter()
        .find(|one| one["title"] == title)?;
    let size = |key| found["bounds"][key].as_u64();
    Some((found["handle"].as_u64()?, size("width")?, size("height")?))
}

/// The stand-in app (`fixtures/standin.py`): its window and its own word on
/// what happened to it.
pub struct Standin {
    _app: Started,
    state: PathBuf,
    pub title: String,
}

impl Standin {
    pub fn state(&self) -> Value {
        let read = fs::read_to_string(&self.state);
        serde_json::from_str(&read.unwrap_or_default()).unwrap_or(Value::Null)
    }

    /// The state once `holds` is true of it: an app answers a moment after
    /// the call that moved it.
    pub fn wait_state(&self, what: &str, holds: impl Fn(&Value) -> bool) -> Value {
        let found = wait_for(|| Some(self.state()).filter(&holds));
        found.unwrap_or_else(|| panic!("the app never shows {what}: {}", self.state()))
    }

    /// Asserts `holds` of the state now and a moment later: nothing was
    /// posted, so nothing arrives.
    pub fn stays(&self, what: &str, holds: impl Fn(&Value) -> bool) {
        for _ in 0..2 {
            assert!(holds(&self.state()), "{what}: {}", self.state());
            sleep(Duration::from_millis(300));
        }
    }
}

/// A private desktop: a window manager, the accessibility registry and
/// stand-in windows.
pub struct Rig {
    parts: Vec<Started>,
    dir: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

/// Where an install keeps the registry daemon, which a desktop starts and
/// a bare session bus does not.
const REGISTRY: [&str; 3] = [
    "/usr/lib/at-spi2-registryd",
    "/usr/libexec/at-spi2-registryd",
    "/usr/lib/at-spi2-core/at-spi2-registryd",
];

impl Drop for Rig {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.dir);
    }
}

impl Rig {
    pub fn new() -> Self {
        let turn = turn();
        let dir = std::env::temp_dir().join(format!("offhand-mcp-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("a directory for the stand-in's state");
        let mut parts = vec![start("openbox", &[])];
        let managed = wait_for(|| offhand(&["windows"]));
        managed.expect("offhand lists the windows once a window manager runs");
        if let Some(registry) = REGISTRY.iter().find(|path| Path::new(path).exists()) {
            // Waits for the line it prints once it owns its name.
            let mut child = Command::new(registry)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .expect("the registry daemon starts");
            let out = child.stdout.take().expect("a piped stdout");
            let (sender, receiver) = channel();
            thread::spawn(move || _ = sender.send(BufReader::new(out).lines().next()));
            parts.push(Started(child));
            _ = receiver.recv_timeout(Duration::from_secs(5));
        }
        Self {
            parts,
            dir,
            _turn: turn,
        }
    }

    /// Opens a stand-in window called `title`, and returns once the CLI
    /// reads all its elements.
    pub fn standin(&mut self, title: &str) -> Standin {
        self.standin_with(title, &[])
    }

    /// The stand-in with `rows` as its third argument: a password field, a
    /// button "Lock" and the names of the keys it receives.
    pub fn standin_rows(&mut self, title: &str) -> Standin {
        self.standin_with(title, &["rows"])
    }

    fn standin_with(&mut self, title: &str, more: &[&str]) -> Standin {
        let state = self.dir.join(format!("{title}.json").replace(' ', "-"));
        let script = tests_dir().join("fixtures/standin.py");
        let mut args = vec![script.to_str().expect("a path"), title, state_str(&state)];
        args.extend_from_slice(more);
        let app = start("python3", &args);
        let ready = wait_for(|| {
            let read = offhand(&["observe", "--title", title])?;
            read.contains("\"Delete\"").then_some(())
        });
        ready.unwrap_or_else(|| panic!("offhand reads the window {title:?}"));
        Standin {
            _app: app,
            state,
            title: title.to_owned(),
        }
    }

    /// A folder of this rig's own, for files a test writes.
    pub fn scratch(&self) -> &Path {
        &self.dir
    }

    /// Starts `offhand mcp --mode <mode>` with the settings file `config`
    /// of the fixtures.
    pub fn server(&self, mode: &str, config: &str) -> Mcp {
        Mcp::start(mode, &tests_dir().join("fixtures").join(config))
    }

    /// Where the X server holds the pointer, by `fixtures/xpointer.py`.
    pub fn pointer(&self) -> (i64, i64) {
        let script = tests_dir().join("fixtures/xpointer.py");
        let out = Command::new("python3")
            .arg(script)
            .output()
            .expect("python3 runs");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut numbers = text
            .split_whitespace()
            .map(|n| n.parse().expect("a number"));
        (numbers.next().expect("x"), numbers.next().expect("y"))
    }

    /// A second X client: a key tapped, held `hold` milliseconds, or the
    /// pointer moved.
    pub fn xfake(&self, args: &[&str]) {
        let script = tests_dir().join("fixtures/xfake.py");
        let done = Command::new("python3").arg(script).args(args).status();
        assert!(done.expect("python3 runs").success(), "xfake {args:?}");
    }
}

fn state_str(path: &Path) -> &str {
    path.to_str().expect("a path")
}
