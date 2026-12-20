//! Which window shows at a screen point and which element is there, on a
//! private X server with the stand-in app, as `linux_rows` says: asked of
//! the platform directly (the only way to reach a point on the title bar, on
//! the frame or off the screen, which a pixel of a picture is never) and
//! through `offhand mcp`, whose click on a pixel core judges by the element
//! the platform names there. The stand-in's own state file is the witness
//! of what was pressed; a bare X window of `fixtures/cover.py` is what lies
//! over the button.

#![cfg(target_os = "linux")]

mod linux_mcp_support;

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use linux_mcp_support::{Mcp, Rig, Started, listed, start, tests_dir, wait_for};
use offhand_core::actions::WindowChange;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{Platform, RawElement, Window, WindowHandle};
use offhand_linux::LinuxPlatform;
use serde_json::{Value, json};

const TITLE: &str = "Point stand-in";
const SECRET: &str = "Tr0ub4dor-9271";

/// The stand-in with a password field that starts with `SECRET`: its
/// state file, which is its own word on what it holds.
struct App {
    _app: Started,
    state: std::path::PathBuf,
}

impl App {
    fn state(&self) -> Value {
        let read = fs::read_to_string(&self.state).unwrap_or_default();
        serde_json::from_str(&read).unwrap_or(Value::Null)
    }

    fn wait(&self, what: &str, holds: impl Fn(&Value) -> bool) -> Value {
        let found = wait_for(|| Some(self.state()).filter(&holds));
        found.unwrap_or_else(|| panic!("the app never shows {what}: {}", self.state()))
    }

    /// Asserts `holds` of the state now and a moment later.
    fn stays(&self, what: &str, holds: impl Fn(&Value) -> bool) {
        for _ in 0..2 {
            assert!(holds(&self.state()), "{what}: {}", self.state());
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}

fn app(rig: &Rig) -> App {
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
struct Cover(Child);

impl Cover {
    fn lay(over: Bounds, flags: &[&str]) -> Self {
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

fn find<'a>(tree: &'a RawElement, name: &str) -> &'a RawElement {
    search(tree, name).unwrap_or_else(|| panic!("no element {name:?}"))
}

fn search<'a>(tree: &'a RawElement, name: &str) -> Option<&'a RawElement> {
    if tree.name == name {
        return Some(tree);
    }
    tree.children.iter().find_map(|child| search(child, name))
}

fn middle(of: &RawElement) -> (i32, i32) {
    let b = of.bounds.expect("a place");
    (b.x + (b.width / 2) as i32, b.y + (b.height / 2) as i32)
}

/// What the platform names for the stand-in's window.
struct Seen {
    platform: LinuxPlatform,
    window: Window,
    tree: RawElement,
}

fn see() -> Seen {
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
fn frame(window: WindowHandle) -> [i32; 4] {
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
fn pixel_of(elements: &[Value], name: &str, origin: (i64, i64)) -> (i64, i64) {
    let found = elements.iter().find(|e| e["name"] == name);
    let b = &found.expect("the element")["bounds"];
    let at = |start: &str, size: &str, from: i64| {
        b[start].as_i64().expect("a number") + b[size].as_i64().expect("a number") / 2 - from
    };
    (at("x", "width", origin.0), at("y", "height", origin.1))
}

fn origin(data: &Value) -> (i64, i64) {
    let b = &data["window"]["bounds"];
    (
        b["x"].as_i64().expect("a number"),
        b["y"].as_i64().expect("a number"),
    )
}

/// Observes with a picture and clicks the pixel in the middle of `name`:
/// whether the click failed, and what it said.
fn click(server: &mut Mcp, name: &str) -> (bool, String) {
    let seen = server.observe(json!({"title": TITLE, "screenshot": true}));
    let data: Value = serde_json::from_str(&seen.reply.text).expect("JSON");
    let (x, y) = pixel_of(&seen.elements, name, origin(&data));
    let reply = server.act(seen.number, &format!("click {x},{y}"));
    (reply.failed, reply.text)
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_point_is_judged_by_the_element_and_the_window_the_server_has_there_under_openbox() {
    let rig = Rig::new();
    let app = app(&rig);
    let Seen {
        mut platform,
        window,
        tree,
    } = see();
    let handle = window.handle;
    let b = window.bounds;

    // A point on a harmless button, on Delete, on the password field.
    for (name, role) in [("Press", Role::Button), ("Delete", Role::Button)] {
        let (x, y) = middle(find(&tree, name));
        assert_eq!(platform.shows_at(handle, x, y), Ok(true), "{name}");
        let there = platform.element_at(handle, x, y).expect("an answer");
        let there = there.unwrap_or_else(|| panic!("an element at {name}"));
        assert_eq!((there.name.as_str(), there.role), (name, role));
        let mine = find(&tree, name);
        assert_eq!(
            (there.bounds, there.state),
            (mine.bounds, mine.state),
            "{name}"
        );
        assert!(there.children.is_empty());
    }
    let (x, y) = middle(find(&tree, "Secret"));
    let secret = platform.element_at(handle, x, y).expect("an answer");
    let secret = secret.expect("the password field");
    assert!(
        secret.state.password && secret.value.is_none(),
        "{secret:?}"
    );
    assert!(!format!("{secret:?}").contains(SECRET));
    assert_eq!(app.state()["secret"], SECRET.len());

    // The title bar and the frame belong to the window, and have no element.
    let [left, right, top, _] = frame(handle);
    let (title, side) = ((b.x + 40, b.y - top / 2), (b.x - left / 2 - 1, b.y + 40));
    for (x, y) in [title, side] {
        if y < b.y || x < b.x {
            assert_eq!(platform.shows_at(handle, x, y), Ok(true), "frame {x},{y}");
            assert_eq!(platform.element_at(handle, x, y), Ok(None), "frame {x},{y}");
        }
    }
    // Just outside the frame: nothing of this window.
    let outside = [
        (b.x - left - 1, b.y + 40),
        (b.x + b.width as i32 + right + 1, b.y + 40),
        (b.x + 40, b.y - top - 1),
    ];
    for (x, y) in outside {
        assert_eq!(platform.shows_at(handle, x, y), Ok(false), "{x},{y}");
        assert_eq!(platform.element_at(handle, x, y), Ok(None), "{x},{y}");
    }

    // Through the binary: Press is pressed with no question, Delete asks,
    // and a click on the password field only gives it the keyboard; its
    // text is in no output.
    let mut server = rig.server("drive", "confirm_quick.toml");
    let (failed, said) = click(&mut server, "Press");
    assert!(!failed, "{said}");
    app.wait("a press by point", |s| s["press"] == 1);
    let (failed, said) = click(&mut server, "Delete");
    assert!(failed && said.contains("needs_confirm"), "{said}");
    let (failed, said) = click(&mut server, "Secret");
    assert!(!failed && !said.contains(SECRET), "{said}");
    app.stays("Delete and the password field untouched", |s| {
        s["delete"] == 0 && s["secret"] == SECRET.len() && s["press"] == 1
    });
    let seen = server.observe(json!({"title": TITLE}));
    assert!(!seen.reply.text.contains(SECRET));
    println!(
        "RAN: LinuxPlatform on openbox: shows_at and element_at at the middle of Press, Delete and \
         Secret (the password field, no value, its text in no output); the title bar and the \
         frame {title:?} {side:?} show the window with no element; points just outside the \
         frame show nothing; offhand mcp: a click on Press pressed it, on Delete \
         needs_confirm, on Secret only focused it, and the app's state is as it was"
    );

    // Part of the window off the screen: no point there shows it.
    let moved = platform.window(handle, Some(WindowChange::Move { x: -100, y: 60 }));
    let moved = moved.expect("the window moves");
    let tree = platform.snapshot(handle).expect("a snapshot");
    let (x, y) = middle(find(&tree, "Delete"));
    assert!(x >= 0 && moved.bounds.x < 0, "{x} {:?}", moved.bounds);
    assert_eq!(platform.shows_at(handle, x, y), Ok(true));
    let seen = platform.element_at(handle, x, y).expect("an answer");
    assert_eq!(seen.map(|one| one.name), Some("Delete".to_owned()));
    for off in [(-50, y), (-1, y)] {
        assert_eq!(
            platform.shows_at(handle, off.0, off.1),
            Ok(false),
            "{off:?}"
        );
        assert_eq!(
            platform.element_at(handle, off.0, off.1),
            Ok(None),
            "{off:?}"
        );
    }
    println!(
        "RAN: the window moved to x {}: a point on it that is on the screen shows it and names \
         Delete, a point of it left of the screen shows nothing",
        moved.bounds.x
    );
}

/// The ids of the processes of this test that run `comm`.
fn children_named(comm: &str) -> Vec<u32> {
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

#[test]
#[ignore = "starts a window manager and a GTK app on the X display, then stops the window manager"]
fn a_point_is_judged_the_same_with_no_window_manager() {
    let rig = Rig::new();
    let app = app(&rig);
    let Seen {
        mut platform,
        window,
        ..
    } = see();
    let handle = window.handle;
    // The window manager this test's rig started ends, as the process
    // this test captured: its list of windows stays, and the windows it
    // framed go back to the root window.
    let _list = StaleList;
    let managers = children_named("openbox");
    assert_eq!(
        managers.len(),
        1,
        "one window manager of this test: {managers:?}"
    );
    let pid = managers[0].to_string();
    assert!(
        Command::new("kill")
            .arg(&pid)
            .status()
            .expect("kill runs")
            .success()
    );
    // Its process has ended once it is a zombie or gone: its frames are undone.
    let ended = wait_for(|| {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        stat.rsplit(") ")
            .next()
            .is_none_or(|rest| rest.starts_with('Z'))
            .then_some(())
    });
    ended.expect("the window manager ends");
    // The handle is the one listed before; the stale list stays.
    let bare = platform.snapshot(handle).expect("the window is still read");
    let (x, y) = middle(find(&bare, "Delete"));
    assert_eq!(platform.shows_at(handle, x, y), Ok(true));
    let there = platform.element_at(handle, x, y).expect("an answer");
    assert_eq!(there.map(|one| one.name), Some("Delete".to_owned()));
    // Just outside the window's own rectangle: nothing.
    let b = bare.bounds.expect("the window's place");
    let past = (b.x + b.width as i32, b.y + 10);
    // Where a frame was, nothing now: the window is bare.
    let left = (b.x - 1, b.y + 10);
    for (x, y) in [past, left, (b.x + 10, b.y - 1)] {
        assert_eq!(platform.shows_at(handle, x, y), Ok(false), "{x},{y}");
        assert_eq!(platform.element_at(handle, x, y), Ok(None), "{x},{y}");
    }
    let _ = &app;
    drop(rig);
    println!(
        "RAN: with the window manager ended (no frame around the window), shows_at and element_at \
         at the middle of Delete say the window and Delete; the pixels just outside its \
         rectangle show nothing"
    );
}

/// A window manager that ended leaves its list of windows on the root
/// window, and the next test would take the display for a managed one.
struct StaleList;

impl Drop for StaleList {
    fn drop(&mut self) {
        let remove = ["-root", "-remove", "_NET_CLIENT_LIST"];
        _ = Command::new("xprop").args(remove).status();
    }
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_window_over_the_button_makes_the_click_refused_whoever_made_it() {
    let rig = Rig::new();
    let app = app(&rig);
    let Seen {
        mut platform,
        window,
        tree,
    } = see();
    let handle = window.handle;
    let mut server = rig.server("drive", "confirm_quick.toml");
    let press = find(&tree, "Press").bounds.expect("a place");
    let (px, py) = middle(find(&tree, "Press"));
    let (dx, dy) = middle(find(&tree, "Notes"));
    let server_pid = children_named_binary();
    let stand_in = app.state()["pid"]
        .as_u64()
        .expect("the app's pid")
        .to_string();
    let server_pid = format!("pid={server_pid}");
    let same_app = format!("pid={stand_in}");
    let kinds: [(&str, Vec<&str>); 6] = [
        ("another app's window", vec!["title=Over"]),
        ("a window of the same app", vec!["title=Over", &same_app]),
        ("an override-redirect window", vec!["override"]),
        ("a window with no process id", vec!["title=Over", "nopid"]),
        ("an input-only window", vec!["override", "inputonly"]),
        (
            "a window with the mark of offhand's question, of offhand's own program",
            vec!["title=Over", "mark", &server_pid],
        ),
    ];
    for (what, flags) in &kinds {
        // The picture of a covered window is refused, so it is taken first.
        let seen = server.observe(json!({"title": TITLE, "screenshot": true}));
        let data: Value = serde_json::from_str(&seen.reply.text).expect("JSON");
        let (x, y) = pixel_of(&seen.elements, "Press", origin(&data));
        let cover = Cover::lay(press, flags);
        let hidden = wait_for(|| (platform.shows_at(handle, px, py) == Ok(false)).then_some(()));
        assert!(
            hidden.is_some(),
            "{what}: the window still shows at the button"
        );
        assert_eq!(platform.element_at(handle, px, py), Ok(None), "{what}");
        // Where the cover is not (the field above), the window shows.
        assert_eq!(platform.shows_at(handle, dx, dy), Ok(true), "{what}");
        if flags.contains(&"mark") {
            // The mark keeps offhand's own list from showing the window; the server's stack does.
            assert!(listed("Over").is_none(), "{what} is listed");
        }
        let reply = server.act(seen.number, &format!("click {x},{y}"));
        assert!(
            reply.failed && reply.text.contains("refused"),
            "{what}: {}",
            reply.text
        );
        app.stays(&format!("{what}: nothing pressed"), |s| {
            s["press"] == 0 && s["delete"] == 0
        });
        drop(cover);
        wait_for(|| (platform.shows_at(handle, px, py) == Ok(true)).then_some(()))
            .expect("the window shows again");
        println!(
            "RAN: {what} laid over Press: shows_at false, element_at None, the click refused, press count 0"
        );
    }
    let (failed, said) = click(&mut server, "Press");
    assert!(!failed, "{said}");
    app.wait("the press with nothing over it", |s| s["press"] == 1);
    println!("RAN: with nothing over it the click on Press pressed it");
}

/// The process of the `offhand mcp` this test started.
fn children_named_binary() -> u32 {
    let found = children_named("offhand");
    *found.first().expect("the server this test started")
}
