//! What the display tests of `linux_point` and `linux_point_cover` share:
//! the stand-in with a password field, a bare X window laid over a
//! rectangle, the platform's view of the stand-in's window, and the
//! processes of the test.
// Each test binary that includes this module uses part of it.
#![allow(dead_code)]

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use offhand_core::perception::Bounds;
use offhand_core::platform::{Platform, RawElement, Window, WindowHandle};
use offhand_linux::LinuxPlatform;
use serde_json::{Value, json};

use crate::linux_mcp_support::{Mcp, Rig, Started, listed, start, tests_dir, wait_for};

pub const TITLE: &str = "Point stand-in";
pub const SECRET: &str = "Tr0ub4dor-9271";

/// The stand-in with a password field that starts with `SECRET`: its
/// state file, which is its own word on what it holds.
pub struct App {
    _app: Started,
    state: std::path::PathBuf,
}

impl App {
    pub fn state(&self) -> Value {
        let read = fs::read_to_string(&self.state).unwrap_or_default();
        serde_json::from_str(&read).unwrap_or(Value::Null)
    }

    pub fn wait(&self, what: &str, holds: impl Fn(&Value) -> bool) -> Value {
        let found = wait_for(|| Some(self.state()).filter(&holds));
        found.unwrap_or_else(|| panic!("the app never shows {what}: {}", self.state()))
    }

    /// Asserts `holds` of the state now and a moment later.
    pub fn stays(&self, what: &str, holds: impl Fn(&Value) -> bool) {
        for _ in 0..2 {
            assert!(holds(&self.state()), "{what}: {}", self.state());
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}

pub fn app(rig: &Rig) -> App {
    let state = rig.scratch().join("point.json");
    let script = tests_dir().join("fixtures/standin.py");
    let args = [
        script.to_str().expect("a path"),
        TITLE,
        state.to_str().expect("a path"),
        "rows",
        SECRET,
    ];
    let started = start("python3", &args);
    wait_for(|| listed(TITLE)).expect("the window is listed");
    App {
        _app: started,
        state,
    }
}

/// A bare X window over a rectangle (`fixtures/cover.py`), gone when this ends.
pub struct Cover(Child);

impl Cover {
    pub fn lay(over: Bounds, flags: &[&str]) -> Self {
        let script = tests_dir().join("fixtures/cover.py");
        let mut child = Command::new("python3")
            .arg(script)
            .args([over.x, over.y].map(|n| n.to_string()))
            .args([over.width, over.height].map(|n| n.to_string()))
            .args(flags)
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let out = child.stdout.take().expect("a piped stdout");
        let said = BufReader::new(out).lines().next();
        assert_eq!(
            said.and_then(Result::ok).as_deref(),
            Some("up"),
            "{flags:?}"
        );
        Self(child)
    }
}

impl Drop for Cover {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

pub fn find<'a>(tree: &'a RawElement, name: &str) -> &'a RawElement {
    search(tree, name).unwrap_or_else(|| panic!("no element {name:?}"))
}

pub fn search<'a>(tree: &'a RawElement, name: &str) -> Option<&'a RawElement> {
    if tree.name == name {
        return Some(tree);
    }
    tree.children.iter().find_map(|child| search(child, name))
}

pub fn middle(of: &RawElement) -> (i32, i32) {
    let b = of.bounds.expect("a place");
    (b.x + (b.width / 2) as i32, b.y + (b.height / 2) as i32)
}

/// What the platform names for the stand-in's window.
pub struct Seen {
    pub platform: LinuxPlatform,
    pub window: Window,
    pub tree: RawElement,
}

pub fn see() -> Seen {
    let mut platform = LinuxPlatform::new(Duration::from_secs(20)).expect("an X server");
    let window = wait_for(|| {
        let all = platform.windows().ok()?;
        all.into_iter().find(|window| window.title == TITLE)
    });
    let window = window.expect("the window");
    let tree = wait_for(|| {
        let tree = platform.snapshot(window.handle).ok()?;
        search(&tree, "Delete").is_some().then_some(tree)
    });
    Seen {
        platform,
        window,
        tree: tree.expect("the window's elements"),
    }
}

/// The window manager's frame: left, right, top and bottom.
pub fn frame(window: WindowHandle) -> [i32; 4] {
    let id = window.0.to_string();
    let out = Command::new("xprop")
        .args(["-id", &id, "_NET_FRAME_EXTENTS"])
        .output()
        .expect("xprop runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let numbers: Vec<i32> = text
        .split('=')
        .nth(1)
        .unwrap_or_default()
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    numbers
        .try_into()
        .unwrap_or_else(|_| panic!("frame extents: {text:?}"))
}

/// The pixel of the picture of the window at `origin` that element `name` has in its middle.
pub fn pixel_of(elements: &[Value], name: &str, origin: (i64, i64)) -> (i64, i64) {
    let found = elements.iter().find(|e| e["name"] == name);
    let b = &found.expect("the element")["bounds"];
    let at = |start: &str, size: &str, from: i64| {
        b[start].as_i64().expect("a number") + b[size].as_i64().expect("a number") / 2 - from
    };
    (at("x", "width", origin.0), at("y", "height", origin.1))
}

pub fn origin(data: &Value) -> (i64, i64) {
    let b = &data["window"]["bounds"];
    (
        b["x"].as_i64().expect("a number"),
        b["y"].as_i64().expect("a number"),
    )
}

/// Observes with a picture and clicks the pixel in the middle of `name`:
/// whether the click failed, and what it said.
pub fn click(server: &mut Mcp, name: &str) -> (bool, String) {
    let seen = server.observe(json!({"title": TITLE, "screenshot": true}));
    let data: Value = serde_json::from_str(&seen.reply.text).expect("JSON");
    let (x, y) = pixel_of(&seen.elements, name, origin(&data));
    let reply = server.act(seen.number, &format!("click {x},{y}"));
    (reply.failed, reply.text)
}

/// The ids of the processes of this test that run `comm`.
pub fn children_named(comm: &str) -> Vec<u32> {
    let me = std::process::id();
    let all = fs::read_dir("/proc").expect("/proc");
    let mut found = Vec::new();
    for entry in all.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let after = stat.rsplit(") ").next().unwrap_or_default();
        let parent: Option<u32> = after.split(' ').nth(1).and_then(|n| n.parse().ok());
        let name = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        if parent == Some(me) && name.trim() == comm {
            found.push(pid);
        }
    }
    found
}

/// A window manager that ended leaves its list of windows on the root
/// window, and the next test would take the display for a managed one.
pub struct StaleList;

impl Drop for StaleList {
    fn drop(&mut self) {
        let remove = ["-root", "-remove", "_NET_CLIENT_LIST"];
        _ = Command::new("xprop").args(remove).status();
    }
}

/// The process of the `offhand mcp` this test started.
pub fn children_named_binary() -> u32 {
    let found = children_named("offhand");
    *found.first().expect("the server this test started")
}
