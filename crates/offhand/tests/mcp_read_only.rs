//! Runs the built binary as `offhand mcp --read-only`. What a read-only
//! server does with each call is tested against a scripted desktop, beside
//! its source; these start the real server, and none of them reads a
//! window.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const HELLO: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#;

const READ_ONLY: &str = "; this server is read-only and offers only observe and status";
/// What the first line of `status` says after the mode.
const PERSON: &str = " on the person's desktop";

fn test_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(relative)
}

fn golden(name: &str) -> String {
    fs::read_to_string(test_file("golden").join(name))
        .expect("a readable golden file")
        .replace("\r\n", "\n")
}

/// Starts `offhand mcp` with `args`, sends it `messages`, one per line,
/// closes its standard input and waits for it to exit.
fn mcp(args: &[&str], messages: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .arg("mcp")
        .args(args)
        // On Linux offhand has a platform where an X11 display is named,
        // and none of these tests is for one: no display is named to the
        // server, so it reaches none.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the offhand binary starts");
    let input: String = messages.iter().map(|line| format!("{line}\n")).collect();
    let mut stdin = child.stdin.take().expect("a piped stdin");
    // A server that refuses to start can exit before it has read anything.
    let closed = |error: std::io::Error| error.kind() == std::io::ErrorKind::BrokenPipe;
    let sent = stdin.write_all(input.as_bytes());
    assert!(sent.map_or_else(closed, |()| true));
    drop(stdin);
    child.wait_with_output().expect("the offhand binary exits")
}

/// Every line the server wrote. Each must be one JSON value.
fn replies(output: &Output) -> Vec<Value> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of JSON"))
        .collect()
}

fn call(id: u8, name: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{name}","arguments":{{}}}}}}"#
    )
}

#[test]
fn it_lists_two_tools_and_answers_the_rest_as_unknown() {
    let config = test_file("fixtures/empty.toml").display().to_string();
    let calls = ["act", "stop", "resume", "unpause", "status"];
    let mut messages = vec![
        HELLO.to_owned(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.to_owned(),
    ];
    messages.extend((3..).zip(calls).map(|(id, name)| call(id, name)));
    let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
    // A dry run asked for by name starts the same server.
    for mode in [&[][..], &["--mode", "dry-run"][..]] {
        let args = [&["--read-only", "--config", &config][..], mode].concat();
        let output = mcp(&args, &messages);
        assert!(output.status.success(), "{mode:?}");
        let replies = replies(&output);
        assert_eq!(replies.len(), 2 + calls.len(), "{replies:?}");
        assert_eq!(
            format!("{:#}\n", replies[1]["result"]),
            golden("mcp_tools_list_read_only.json")
        );
        for (reply, name) in replies[2..].iter().zip(&calls[..4]) {
            assert!(reply.get("result").is_none(), "{reply}");
            assert_eq!(reply["error"]["code"], -32602, "{reply}");
            let message = format!("unknown tool `{name}`{READ_ONLY}");
            assert_eq!(reply["error"]["message"], message, "{reply}");
        }
        // `stop` stopped nothing.
        let text = format!("mode dry-run{PERSON}{READ_ONLY}\nwindow none\nsnapshot none\nrunning");
        let status = json!({ "content": [{ "type": "text", "text": text }], "isError": false });
        assert_eq!(replies[6]["result"], status);
    }
}

/// Revision 2026-07-28 reaches the same two tools.
#[test]
fn revision_2026_07_28_lists_the_same_two_tools() {
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
    let list = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{{{meta}}}}}"#);
    let act = format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"act","arguments":{{"snapshot":1,"commands":"wait 1"}},{meta}}}}}"#
    );
    let config = test_file("fixtures/empty.toml").display().to_string();
    let output = mcp(&["--read-only", "--config", &config], &[&list, &act]);
    assert!(output.status.success());
    let replies = replies(&output);
    let golden: Value = serde_json::from_str(&golden("mcp_tools_list_read_only.json")).unwrap();
    assert_eq!(replies[0]["result"]["tools"], golden["tools"]);
    let message = format!("unknown tool `act`{READ_ONLY}");
    assert_eq!(replies[1]["error"]["message"], message, "{}", replies[1]);
}

/// Revision 2025-06-18, the oldest handshake, reaches the same two tools.
#[test]
fn revision_2025_06_18_lists_the_same_two_tools() {
    let hello = HELLO.replace("2025-11-25", "2025-06-18");
    let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
    let config = test_file("fixtures/empty.toml").display().to_string();
    let output = mcp(&["--read-only", "--config", &config], &[&hello, list]);
    assert!(output.status.success());
    let replies = replies(&output);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    let tools = replies[1]["result"]["tools"].as_array();
    let names: Vec<&Value> = tools
        .into_iter()
        .flatten()
        .map(|tool| &tool["name"])
        .collect();
    assert_eq!(names, ["observe", "status"], "{}", replies[1]);
}

/// The flag outranks a default in the config file: the file names a mode
/// that acts, and the server starts all the same, with a dry-run session.
/// Only a mode on the command line contradicts the flag.
#[test]
fn it_overrides_a_mode_that_the_config_file_names() {
    let config = test_file("fixtures/background.toml").display().to_string();
    let args = ["--read-only", "--config", &config];
    let output = mcp(&args, &[HELLO, &call(2, "status")]);
    let said = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}");
    let replies = replies(&output);
    assert_eq!(replies.len(), 2, "{replies:?}");
    let text = format!("mode dry-run{PERSON}{READ_ONLY}\nwindow none\nsnapshot none\nrunning");
    let status = json!({ "content": [{ "type": "text", "text": text }], "isError": false });
    assert_eq!(replies[1]["result"], status);
}

#[test]
fn it_is_refused_beside_a_mode_that_acts() {
    for mode in ["background", "auto", "drive"] {
        for args in [
            ["--read-only", "--mode", mode],
            ["--mode", mode, "--read-only"],
        ] {
            let output = mcp(&args, &[HELLO]);
            assert_eq!(output.status.code(), Some(2), "{args:?}");
            assert!(output.stdout.is_empty(), "{args:?}");
            let said = String::from_utf8_lossy(&output.stderr);
            assert!(said.contains("--read-only"), "{said}");
            assert!(said.contains(&format!("--mode {mode}")), "{said}");
        }
    }
}

/// The server these tests start is told of no display, whatever display
/// the computer that runs them has: `observe` says that it found none.
#[cfg(target_os = "linux")]
#[test]
fn no_display_is_named_to_the_server() {
    let config = test_file("fixtures/empty.toml").display().to_string();
    let args = ["--read-only", "--config", &config];
    let output = mcp(&args, &[HELLO, &call(2, "observe")]);
    assert!(output.status.success());
    let reply = replies(&output)[1].to_string();
    assert!(reply.contains("DISPLAY is not set"), "{reply}");
}

#[test]
fn help_names_the_option() {
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(["mcp", "--help"])
        .output()
        .expect("the offhand binary runs");
    let shown = String::from_utf8_lossy(&output.stdout);
    assert!(shown.contains("  --read-only  "), "{shown}");
}
