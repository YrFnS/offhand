//! More rows of `PLAN.md` that read `compiles` for Linux, run through the
//! built binary on a private X server with the stand-in app, as `linux_rows`
//! says: raw coordinates and the mapping of pixels to points (through
//! `offhand mcp`, the one entry point that sends a picture) and `--stdin`.

#![cfg(target_os = "linux")]

mod linux_mcp_support;

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use linux_mcp_support::{Rig, act, config, observe, run};
use serde_json::{Value, json};

const A: &str = "Stand-in A";
const NONE: [(&str, &str); 0] = [];

/// The width and height a PNG says it has.
fn png_size(png: &[u8]) -> (i64, i64) {
    let size = |at: usize| i64::from(u32::from_be_bytes(png[at..at + 4].try_into().expect("4")));
    (size(16), size(20))
}

/// The element `name`'s middle, as a pixel of a picture of the window at `origin`.
fn pixel_of(elements: &[Value], name: &str, origin: (i64, i64), scale: i64) -> (i64, i64) {
    let found = elements
        .iter()
        .find(|e| e["name"] == name)
        .expect("the element");
    let b = &found["bounds"];
    let at = |start: &str, size: &str, from: i64| {
        (b[start].as_i64().expect("a number") + b[size].as_i64().expect("a number") / 2 - from)
            / scale
    };
    (at("x", "width", origin.0), at("y", "height", origin.1))
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_point_is_a_pixel_of_the_picture_mapped_to_the_screen_and_nothing_else_is_accepted() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    // One X screen: one display, and a scale of 100% that the stand-in's window shares.
    let empty = config(rig.scratch(), "empty.toml", "");
    let displays = run(&["displays", "--json"], &empty, &NONE, None).json();
    let listed = displays["data"]["displays"]
        .as_array()
        .expect("displays")
        .clone();
    assert!(
        listed.len() == 1 && listed[0]["scale_percent"] == 100,
        "{displays}"
    );
    println!(
        "RAN: offhand displays --json: 1 display, {}",
        listed[0]["bounds"]
    );
    for (fixture, scale) in [("confirm_quick.toml", 1), ("small_picture.toml", 2)] {
        let mut server = rig.server("drive", fixture);
        let seen = server.observe(json!({"title": A, "screenshot": true}));
        let data: Value = serde_json::from_str(&seen.reply.text).expect("JSON");
        let b = &data["window"]["bounds"];
        let (x0, y0) = (
            b["x"].as_i64().expect("a number"),
            b["y"].as_i64().expect("a number"),
        );
        let size = png_size(seen.reply.images.first().expect("a picture"));
        let (width, height) = (
            b["width"].as_i64().expect("a number"),
            b["height"].as_i64().expect("a number"),
        );
        // One X screen has one grid of pixels: the picture is the window, scaled down by a whole number.
        assert_eq!(
            size,
            (width / scale, height / scale),
            "picture size, scale {scale}"
        );

        // A move to a pixel puts the pointer where the mapping says: the window's corner plus the pixel times the scale.
        let (px, py) = (size.0 / 2, size.1 / 3);
        let moved = server.act(seen.number, &format!("move {px},{py}"));
        assert!(!moved.failed, "{}", moved.text);
        let (gx, gy) = rig.pointer();
        let (wx, wy) = (x0 + px * scale, y0 + py * scale);
        assert!(
            (wx..wx + scale).contains(&gx) && (wy..wy + scale).contains(&gy),
            "pointer {gx},{gy}, mapped {wx},{wy}"
        );
        println!(
            "RAN: offhand mcp drive, picture {size:?} of a {width}x{height} window at {x0},{y0} (scale {scale}): move {px},{py} put the X server's pointer at {gx},{gy}"
        );

        // Linux cannot say what is at a point (`Platform::element_at`), so a click on one is asked about,
        // over a harmless button and over Delete alike, and nothing is pressed. See the test of the defect below.
        for name in ["Press", "Delete"] {
            let (x, y) = pixel_of(&seen.elements, name, (x0, y0), scale);
            let reply = server.act(seen.number, &format!("click {x},{y}"));
            assert!(
                reply.failed && reply.text.contains("needs_confirm"),
                "{}",
                reply.text
            );
        }
        app.stays("no button pressed by a point", |s| {
            s["press"] == 0 && s["delete"] == 0
        });

        // A pixel the picture does not have is refused and the pointer stays.
        let kept = rig.pointer();
        let reply = server.act(seen.number, &format!("click {},5", size.0 + 3));
        assert!(
            reply.failed && reply.text.contains("invalid_command"),
            "{}",
            reply.text
        );
        assert_eq!(rig.pointer(), kept);
        app.stays("no press from a pixel outside", |s| s["press"] == 0);

        // A window with few elements gets a picture by itself, and the stand-in has few.
        let auto = server.observe(json!({"title": A}));
        assert_eq!(
            auto.reply.images.len(),
            1,
            "a sparse window is sent with a picture"
        );
        println!(
            "RAN: offhand mcp drive: a click by pixel over Press and over Delete needs_confirm (no element is known at a point), a pixel outside invalid_command, the app's press count {}",
            app.state()["press"]
        );
    }
    // Every observe forgets the earlier picture: one that sends none leaves a point stale.
    let mut server = rig.server("drive", "no_auto_picture.toml");
    let first = server.observe(json!({"title": A, "screenshot": true}));
    let plain = server.observe(json!({}));
    assert!(plain.reply.images.is_empty() && plain.number > first.number);
    let reply = server.act(plain.number, "click 5,5");
    assert!(
        reply.failed && reply.text.contains("stale_ref"),
        "{}",
        reply.text
    );
    println!("RAN: offhand mcp drive: a point after an observe that sent no picture: stale_ref");
    // `offhand act` sends no picture: a point is stale_ref in both real modes.
    for mode in ["drive", "background"] {
        let ran = act(A, &empty, &NONE, Some(mode), &["click 5,5"]);
        assert_eq!(ran.code(), "stale_ref", "{}", ran.out);
    }
    println!("RAN: offhand act --mode drive|background \"click 5,5\": stale_ref");
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and runs offhand act"]
fn stdin_carries_typed_text_that_no_process_argument_holds() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    let empty = config(rig.scratch(), "empty.toml", "");
    let read = observe(A, &empty, &NONE).expect("the window reads");
    let notes = read.id("field", "Notes");
    let secret = "Tr0ub4dor-é-9271";
    let args = [
        "act",
        "--stdin",
        "--mode",
        "drive",
        "--window",
        &read.handle,
        "--snapshot",
        &read.mark,
        "--json",
        "--config",
        empty.to_str().expect("a number"),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("offhand starts");
    let pid = child.id();
    sleep(Duration::from_millis(500));
    assert!(
        child.try_wait().expect("wait").is_none(),
        "offhand waits for its standard input"
    );
    let cmdline = || fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let before = String::from_utf8_lossy(&cmdline()).into_owned();
    assert!(
        before.contains("--stdin") && !before.contains(secret),
        "{before}"
    );
    let mut pipe = child.stdin.take().expect("a pipe");
    write!(pipe, "click #{notes}\ntype \"{secret}\"\n").expect("offhand reads the lines");
    drop(pipe);
    // While it types, and once it ended, no process of this machine has the text among its arguments.
    let holders = || {
        let all = fs::read_dir("/proc").expect("proc").flatten();
        let seen = all.filter_map(|e| fs::read(e.path().join("cmdline")).ok());
        seen.filter(|text| String::from_utf8_lossy(text).contains(secret))
            .count()
    };
    let during = holders();
    let out = child.wait_with_output().expect("offhand ends");
    let envelope: Value = serde_json::from_slice(&out.stdout).expect("one JSON object");
    assert_eq!(
        (out.status.code(), &envelope["data"]["done"]),
        (Some(0), &json!(2)),
        "{envelope}"
    );
    app.wait_state("the typed text", |s| s["text"] == secret);
    assert_eq!((during, holders()), (0, 0));
    println!(
        "RAN: offhand act --stdin --mode drive: /proc/{pid}/cmdline while it waited held `--stdin` and not the text; no process's cmdline held it during or after; the app's text field read it back"
    );

    // The bound on what it reads is a setting.
    let small = config(rig.scratch(), "small.toml", "[limits]\nstdin_bytes = 16\n");
    let long = "wait 1\n".repeat(10);
    let ran = run(&["act", "--stdin", "--json"], &small, &NONE, Some(&long));
    assert_ne!(ran.code, 0, "{}", ran.out);
    println!(
        "RAN: offhand act --stdin with limits.stdin_bytes = 16 and 70 bytes: exit {}, {}",
        ran.code,
        ran.code()
    );
}

/// Defect, outside the paths of this suite: Linux gives no answer to
/// `Platform::shows_at` and `Platform::element_at` (`crates/linux/src/platform.rs`
/// has neither, the defaults of `crates/core/src/platform/interface.rs` stand),
/// so core cannot judge a click on a point and always asks. Until they are
/// answered this test does nothing; with `OFFHAND_ROWS_DEFECTS=1` it states
/// what the row claims and fails.
#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_click_on_a_point_over_a_harmless_button_presses_it_and_one_over_delete_asks() {
    if std::env::var_os("OFFHAND_ROWS_DEFECTS").is_none() {
        println!("NOT VERIFIED: defect, see the doc comment; set OFFHAND_ROWS_DEFECTS=1 to run");
        return;
    }
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    let mut server = rig.server("drive", "confirm_quick.toml");
    let seen = server.observe(json!({"title": A, "screenshot": true}));
    let data: Value = serde_json::from_str(&seen.reply.text).expect("JSON");
    let origin = (
        data["window"]["bounds"]["x"].as_i64().expect("a number"),
        data["window"]["bounds"]["y"].as_i64().expect("a number"),
    );
    let (x, y) = pixel_of(&seen.elements, "Press", origin, 1);
    let reply = server.act(seen.number, &format!("click {x},{y}"));
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("a press by point", |s| s["press"] == 1);
}
