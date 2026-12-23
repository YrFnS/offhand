//! Runs the built binary as `offhand mcp` on a private X server, with a
//! window manager, the accessibility registry and a GTK 3 stand-in app
//! (`fixtures/standin.py`), and speaks MCP to it over standard input and
//! output. Ignored by default; run it under a private virtual server and
//! session bus, with Wayland hidden from GTK:
//! `env -u WAYLAND_DISPLAY GDK_BACKEND=x11 xvfb-run -a dbus-run-session --
//! cargo test -p offhand --test linux_mcp -- --ignored --nocapture`.
//! It needs `openbox`, `python3` with GTK 3 (`python3-gi`,
//! `gir1.2-gtk-3.0`) and the accessibility bus.
//!
//! The server's word is never the proof. Each test reads the stand-in's own
//! state file, which the app rewrites on every change, a second `observe`,
//! or the window list of the CLI.

#![cfg(target_os = "linux")]

mod linux_mcp_support;

use linux_mcp_support::{Rig, listed};
use serde_json::json;

const A: &str = "Stand-in A";
const B: &str = "Stand-in B";

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn observe_returns_a_snapshot_a_mark_and_a_picture_of_the_window() {
    let mut rig = Rig::new();
    let app = rig.standin(A);
    let mut server = rig.server("dry-run", "empty.toml");

    let seen = server.observe(json!({"title": A}));
    assert!(seen.number >= 1);
    seen.id("button", "Press");
    // A second read gives a new snapshot number of the same elements.
    let again = server.observe(json!({}));
    assert_eq!(again.elements, seen.elements);
    assert!(again.number > seen.number, "each observe is a snapshot");
    println!(
        "RAN: offhand mcp observe: snapshot {}, a second read gives snapshot {} and the same elements",
        seen.number, again.number
    );

    // The picture is a PNG of the size the window has, by the app's own
    // word and by the window list of the CLI.
    let picture = server.call("observe", json!({"screenshot": true}));
    let png = picture.images.first().expect("a picture follows");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let size = |at: usize| u64::from(u32::from_be_bytes(png[at..at + 4].try_into().expect("4")));
    let (width, height) = (size(16), size(20));
    let state = app.state();
    assert_eq!(json!([width, height]), state["size"], "the app's own size");
    let (_, listed_width, listed_height) = listed(A).expect("the CLI lists the window");
    assert_eq!((width, height), (listed_width, listed_height));
    println!("RAN: offhand mcp observe screenshot: a PNG of {width}x{height}, the window's size");
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn background_mode_sets_and_checks_and_refuses_what_needs_the_pointer_or_keyboard() {
    let mut rig = Rig::new();
    let app = rig.standin(A);
    let mut server = rig.server("background", "empty.toml");

    let seen = server.observe(json!({"title": A}));
    let reply = server.act(
        seen.number,
        &format!("set #{} \"written\"", seen.id("field", "Notes")),
    );
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("the text set", |state| state["text"] == "written");
    println!("RAN: offhand mcp act (background) set: the app holds the text");

    let seen = server.observe(json!({}));
    let reply = server.act(
        seen.number,
        &format!("check #{}", seen.id("checkbox", "Agree")),
    );
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("the box checked", |state| state["checked"] == true);
    let seen = server.observe(json!({}));
    let reply = server.act(
        seen.number,
        &format!("click #{}", seen.id("checkbox", "Agree")),
    );
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("the box unchecked", |state| state["checked"] == false);
    println!(
        "RAN: offhand mcp act (background) check and click: the app's box was checked, then cleared"
    );

    // Typed text and a key need the keyboard, and nothing reaches the app.
    let seen = server.observe(json!({}));
    for line in ["type \"more\"", "key x"] {
        let reply = server.act(seen.number, line);
        assert!(
            reply.failed && reply.text.contains("needs_drive"),
            "{line}: {}",
            reply.text
        );
    }
    app.stays("the text as it was", |state| state["text"] == "written");
    println!(
        "RAN: offhand mcp act (background) type and key: needs_drive, the app's text unchanged"
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn drive_mode_clicks_types_ascii_and_non_ascii_and_presses_keys() {
    let mut rig = Rig::new();
    let app = rig.standin(A);
    let mut server = rig.server("drive", "empty.toml");

    let seen = server.observe(json!({"title": A}));
    let reply = server.act(
        seen.number,
        &format!("click #{}", seen.id("button", "Press")),
    );
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("one press", |state| state["press"] == 1);
    println!("RAN: offhand mcp act (drive) click: the app counts one press");

    // The click on the field gives it the keyboard, then text goes there.
    let seen = server.observe(json!({}));
    let field = seen.id("field", "Notes");
    let reply = server.act(seen.number, &format!("click #{field}\ntype \"abc é\""));
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("the typed text", |state| state["text"] == "abc é");
    println!("RAN: offhand mcp act (drive) type \"abc é\": the app's field holds exactly that");

    let seen = server.observe(json!({}));
    let reply = server.act(seen.number, "key backspace\nkey z");
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("the keys", |state| state["text"] == "abc z");
    println!("RAN: offhand mcp act (drive) key backspace, key z: the app's field holds \"abc z\"");
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_batch_that_names_an_older_snapshot_is_refused_and_changes_nothing() {
    let mut rig = Rig::new();
    let app = rig.standin(A);
    let mut server = rig.server("background", "empty.toml");

    let old = server.observe(json!({"title": A}));
    let press = old.id("button", "Press");
    let new = server.observe(json!({}));
    let reply = server.act(old.number, &format!("click #{press}"));
    assert!(
        reply.failed && reply.text.contains("stale_ref"),
        "{}",
        reply.text
    );
    app.stays("no press", |state| state["press"] == 0);
    // The newer snapshot still works: the refusal was about the number.
    let reply = server.act(new.number, &format!("click #{press}"));
    assert!(!reply.failed, "{}", reply.text);
    app.wait_state("one press", |state| state["press"] == 1);
    println!(
        "RAN: offhand mcp act with snapshot {}, after {}: stale_ref, no press; {} works",
        old.number, new.number, new.number
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn one_server_works_in_two_windows_and_never_in_the_one_that_is_not_meant() {
    let mut rig = Rig::new();
    let first = rig.standin(A);
    let second = rig.standin(B);
    let mut server = rig.server("background", "empty.toml");

    let a = server.observe(json!({"title": A}));
    let b = server.observe(json!({"title": B}));
    let reply = server.act(a.number, &format!("click #{}", a.id("button", "Press")));
    assert!(
        reply.failed && reply.text.contains("stale_ref"),
        "{}",
        reply.text
    );
    let line = format!("set #{} \"from A\"", b.id("field", "Notes"));
    let reply = server.act(b.number, &line);
    assert!(!reply.failed, "{}", reply.text);
    second.wait_state("the text in B", |state| state["text"] == "from A");
    first.stays("nothing in A", |state| {
        state["press"] == 0 && state["text"] != "from A"
    });

    let a = server.observe(json!({"title": A}));
    let reply = server.act(a.number, &format!("click #{}", a.id("button", "Press")));
    assert!(!reply.failed, "{}", reply.text);
    first.wait_state("a press in A", |state| state["press"] == 1);
    second.stays("no press in B", |state| state["press"] == 0);
    let status = server.call("status", json!({})).text;
    assert!(status.contains("\nother window "), "{status}");
    println!("RAN: offhand mcp: one server set a text in window B and went back to window A");
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn with_one_window_to_a_session_a_second_one_is_refused() {
    let mut rig = Rig::new();
    let first = rig.standin(A);
    let second = rig.standin(B);
    let mut server = rig.server("background", "one_window.toml");

    let seen = server.observe(json!({"title": A}));
    let refused = server.call("observe", json!({"title": B, "json": true}));
    assert!(refused.failed, "{}", refused.text);
    println!(
        "RAN: offhand mcp observe of a second window: {}",
        refused.text
    );
    let again = server.observe(json!({}));
    assert!(
        again.elements.iter().any(|one| one["name"] == A),
        "still window A"
    );
    let reply = server.act(
        again.number,
        &format!("click #{}", seen.id("button", "Press")),
    );
    assert!(!reply.failed, "{}", reply.text);
    first.wait_state("a press in A", |state| state["press"] == 1);
    second.stays("no press in B", |state| state["press"] == 0);
    println!("RAN: offhand mcp: after the refusal, observe and act still serve window A");
}
