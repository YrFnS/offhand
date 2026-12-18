//! Runs the built binary with `screenshot` on a real X server. Ignored by
//! default; run under a private virtual server, so that nothing shows on a
//! desktop and no picture is taken of one:
//! `xvfb-run -a cargo test -p offhand --test linux_screenshot -- --ignored --nocapture`.
//! It needs `openbox` and `gtk3-demo` (Debian: `openbox`, `gtk-3-examples`).
//!
//! The test starts a window manager and one GTK demo window, and stops both
//! by the process ids it started them under. The demo is told to use X11
//! only, so it opens on the display `DISPLAY` names and never on a Wayland
//! desktop. Nothing is done to the window. The pictures go to one file in
//! the temporary folder, which is deleted before the test ends.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs, process};

use serde_json::{Value, json};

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
/// ends with 0.
fn offhand(args: &[&str]) -> Result<String, String> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let mut command = Command::new(env!("CARGO_BIN_EXE_offhand"));
    command.args(args).arg("--config").arg(config);
    let output = command.output().expect("the offhand binary runs");
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(printed)
    } else {
        Err(printed)
    }
}

/// What `offhand <args> --json` holds under `data`, when it ends with 0.
fn data(args: &[&str]) -> Option<Value> {
    let printed = offhand(&[args, &["--json"]].concat()).ok()?;
    let printed: Value = serde_json::from_str(&printed).expect("one JSON object");
    assert_eq!(printed["command"], args[0]);
    assert_eq!(printed["ok"], true, "{printed}");
    Some(printed["data"].clone())
}

/// The demo's window as `offhand windows` lists it.
fn demo_window() -> Option<Value> {
    let windows = data(&["windows"])?["windows"].take();
    let mut windows = windows.as_array()?.iter();
    windows.find(|window| window["app"] == DEMO).cloned()
}

/// The size a PNG file says it has, in the header every such file starts
/// with: the eight bytes of its signature, then the chunk `IHDR`.
fn png_size(file: &Path) -> (u64, u64) {
    let bytes = fs::read(file).expect("the picture was written");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&bytes[12..16], b"IHDR");
    let number = |at: usize| {
        let four = bytes[at..at + 4].try_into().expect("four bytes");
        u64::from(u32::from_be_bytes(four))
    };
    (number(16), number(20))
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display and takes pictures of both"]
fn the_binary_writes_a_png_of_the_demo_window_and_of_the_display() {
    // On a display that has a window manager already, this one ends itself.
    let _window_manager = start("openbox");
    let managed = wait_for(|| offhand(&["windows"]).ok());
    managed.expect("offhand lists the windows once a window manager runs");
    let _demo = start(DEMO);
    let file = format!("offhand-linux-screenshot-{}.png", process::id());
    let file = env::temp_dir().join(file);
    let out = file.to_str().expect("a path that is text");

    // A window manager places a new window a moment after it lists it:
    // the picture counts once the window is listed at one place before
    // and after it.
    let by_app = ["screenshot", "--app", DEMO, "--out", out];
    let taken = wait_for(|| {
        let before = demo_window()?;
        let text = offhand(&by_app).ok()?;
        (demo_window()? == before).then_some((before, text))
    });
    let (window, text) = taken.expect("offhand takes a picture of the demo's window");
    let (handle, bounds) = (window["handle"].to_string(), &window["bounds"]);
    let size = (bounds["width"].as_u64(), bounds["height"].as_u64());
    let (Some(width), Some(height)) = size else {
        panic!("the window is listed with its size: {window}");
    };
    let lines: Vec<&str> = text.lines().collect();
    let head = format!("window {handle} \"{DEMO}\" {}", window["title"]);
    assert!(lines[0].starts_with(&head), "{} is not {head}", lines[0]);
    // A pixel of the picture is a screen point: X has no scale.
    let (x, y) = (&bounds["x"], &bounds["y"]);
    let rest = [
        format!("image {width}x{height} pixels"),
        format!("screen {x},{y} {width}x{height} points"),
        "scale 1 1 points per pixel".to_owned(),
    ];
    assert_eq!(lines[1..], rest);
    assert_eq!(png_size(&file), (width, height));
    let screen = &rest[1];
    println!("RAN: offhand screenshot --app {DEMO}: a PNG of {width}x{height}; {screen}");

    let by_handle = data(&["screenshot", "--window", &handle, "--out", out]);
    let by_handle = by_handle.expect("the window is captured by its handle");
    let size = json!({ "width": width, "height": height });
    assert_eq!(by_handle["window"], window);
    assert_eq!(by_handle["image"], size);
    assert_eq!(by_handle["captured"], size);
    assert_eq!(&by_handle["screen"], bounds);
    assert_eq!(by_handle["scale"], json!({ "x": 1.0, "y": 1.0 }));
    assert_eq!(by_handle["scaled_down"], false);
    assert_eq!(png_size(&file), (width, height));

    let displays = data(&["displays"]).expect("the displays")["displays"].take();
    let displays = displays.as_array().expect("a list");
    let display = data(&["screenshot", "--display", "1", "--out", out]);
    let display = display.expect("the first display is captured");
    assert_eq!(display["display"], 1);
    assert_eq!(display["screen"], displays[0]["bounds"]);
    let (captured, image) = (&display["captured"], &display["image"]);
    assert_eq!(captured["width"], display["screen"]["width"]);
    assert_eq!(captured["height"], display["screen"]["height"]);
    // The picture itself is no larger than the setting lets it be.
    let written = (image["width"].as_u64(), image["height"].as_u64());
    assert_eq!((Some(png_size(&file).0), Some(png_size(&file).1)), written);
    println!("RAN: offhand screenshot --display 1: a PNG of {image}, of {captured} captured");

    let beyond = (displays.len() + 1).to_string();
    let refused = offhand(&["screenshot", "--display", &beyond, "--json", "--out", out]);
    let refused = refused.expect_err("no display has that number");
    let refused: Value = serde_json::from_str(&refused).expect("one JSON object");
    assert_eq!(refused["error"]["code"], "stale_ref", "{refused}");
    fs::remove_file(&file).expect("the picture is deleted");
}
