//! The limits, the safety gate, the stop key and the pause of `offhand mcp`
//! on a private X server. A part of `linux_mcp`, which says how its tests
//! run and what they need.
//!
//! The stop key and the pause are tested with a second X client
//! (`fixtures/xfake.py`) that posts through XTEST, which the server counts as
//! input it did not post itself. A drive batch of a click and a long `wait`
//! shows by the app's own press count that it is in the wait; only then does
//! the second client post.

#![cfg(target_os = "linux")]

mod linux_mcp_support;

use std::time::{Duration, Instant};

use linux_mcp_support::{Rig, Standin};
use serde_json::json;

const A: &str = "Stand-in A";
/// `drive.pause_grace_millis` of the defaults: input this soon after a
/// batch begins does not pause it. The press is seen after the batch
/// began, so a wait this long past it is outside the grace.
const GRACE_MILLIS: u64 = 300;
const LONG_WAIT: &str = "wait 8000";

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn limits_of_the_config_file_bound_a_batch_and_the_session() {
    let mut rig = Rig::new();
    let _app = rig.standin(A);
    let mut server = rig.server("background", "small_limits.toml");

    let seen = server.observe(json!({"title": A}));
    let reply = server.act(seen.number, "wait 1\nwait 1\nwait 1");
    assert!(reply.failed, "{}", reply.text);
    println!(
        "RAN: offhand mcp act of 3 lines, limits.batch_lines = 2: {}",
        reply.text
    );
    let reply = server.act(seen.number, "wait 1\nwait 1");
    assert!(!reply.failed, "{}", reply.text);
    assert!(!server.status().contains("used up"));
    // The third line of the session runs; the fourth is refused.
    let reply = server.act(seen.number, "wait 1\nwait 1");
    assert!(
        reply.failed && reply.text.starts_with("ran 1 line"),
        "{}",
        reply.text
    );
    assert!(reply.text.contains("session_lines"), "{}", reply.text);
    let status = server.status();
    assert!(status.contains("used up"), "{status}");
    println!(
        "RAN: offhand mcp act of 2 more lines, limits.session_lines = 3: ran 1, then refused; status: {}",
        status.lines().last().unwrap_or_default()
    );
    let reply = server.act(seen.number, "wait 1");
    assert!(reply.failed, "{}", reply.text);
    println!(
        "RAN: offhand mcp act after the session is used up: {}",
        reply.text
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_click_on_a_risk_word_ends_needs_confirm_and_the_button_is_not_pressed() {
    let mut rig = Rig::new();
    let app = rig.standin(A);
    for mode in ["drive", "background"] {
        let mut server = rig.server(mode, "confirm_quick.toml");
        let seen = server.observe(json!({"title": A}));
        let reply = server.act(
            seen.number,
            &format!("click #{}", seen.id("button", "Delete")),
        );
        assert!(
            reply.failed && reply.text.contains("needs_confirm"),
            "{}",
            reply.text
        );
        app.stays("Delete not pressed", |state| state["delete"] == 0);
        // The same line on a harmless button runs, so the gate and not the
        // mode is what held Delete back.
        let reply = server.act(
            seen.number,
            &format!("click #{}", seen.id("button", "Press")),
        );
        assert!(!reply.failed, "{}", reply.text);
        println!(
            "RAN: offhand mcp act ({mode}) click on \"Delete\": needs_confirm, the app's delete count 0"
        );
    }
    app.wait_state("a press from each mode", |state| state["press"] == 2);
}

/// Starts a drive batch of one click and a long wait, and returns once the
/// app shows the click (`presses` in all) and the grace of the pause is over.
fn in_the_wait(server: &mut linux_mcp_support::Mcp, app: &Standin, presses: u64) -> u64 {
    let seen = server.observe(json!({"title": A}));
    let press = seen.id("button", "Press");
    let batch = server.begin(
        "act",
        json!({"snapshot": seen.number, "commands": format!("click #{press}\n{LONG_WAIT}")}),
    );
    app.wait_state("the click", |state| state["press"] == presses);
    std::thread::sleep(Duration::from_millis(GRACE_MILLIS + 100));
    batch
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn esc_tapped_twice_by_a_second_client_stops_the_session() {
    let mut rig = Rig::new();
    let app = rig.standin(A);
    let mut server = rig.server("drive", "empty.toml");
    let began = Instant::now();
    let batch = in_the_wait(&mut server, &app, 1);
    rig.xfake(&["tap", "Escape", "80", "2"]);
    let reply = server.finish(batch);
    assert!(
        reply.failed && reply.text.contains("stop key"),
        "{}",
        reply.text
    );
    assert!(
        began.elapsed() < Duration::from_secs(8),
        "the wait was cut short"
    );
    let status = server.status();
    assert!(status.contains("stopped by the person"), "{status}");
    let seen = server.call("observe", json!({}));
    let refused = server.act(1, "wait 1");
    assert!(
        refused.failed && refused.text.contains("refused"),
        "{}",
        refused.text
    );
    println!(
        "RAN: offhand mcp drive batch, Esc x2 from a second client: batch ended ({}); status: {}; act: {}; observe: {}",
        reply.text.replace('\n', " | "),
        status.lines().last().unwrap_or_default(),
        refused.text,
        seen.text
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_second_clients_key_or_pointer_move_pauses_the_session_until_unpause() {
    let mut rig = Rig::new();
    let app = rig.standin(A);
    let mut server = rig.server("drive", "empty.toml");
    let inputs: [(&[&str], &str); 2] = [
        (&["tap", "Shift_L", "80"], "a key"),
        (&["move", "2", "2"], "a pointer move"),
    ];
    for (turn, (input, what)) in (1..).zip(inputs) {
        let batch = in_the_wait(&mut server, &app, turn);
        rig.xfake(input);
        let reply = server.finish(batch);
        assert!(
            reply.failed && reply.text.contains("paused"),
            "{what}: {}",
            reply.text
        );
        let status = server.status();
        assert!(status.contains("paused"), "{what}: {status}");
        let seen = server.observe(json!({}));
        let refused = server.act(seen.number, "wait 1");
        assert!(
            refused.failed && refused.text.contains("paused"),
            "{what}: {}",
            refused.text
        );
        let lifted = server.call("unpause", json!({}));
        assert!(!lifted.failed, "{what}: {}", lifted.text);
        assert!(server.status().contains("running"));
        let ran = server.act(seen.number, "wait 1");
        assert!(!ran.failed, "{what}: {}", ran.text);
        println!(
            "RAN: offhand mcp drive batch, {what} from a second client: batch ended ({}); act: {}; unpause: {}; act again: {}",
            reply.text.replace('\n', " | "),
            refused.text,
            lifted.text,
            ran.text
        );
    }
}
