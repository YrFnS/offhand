//! Runs the built binary. The golden files freeze the text and JSON output;
//! changing one is a breaking change. `act` in a real mode is in `act.rs`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const LINES: [&str; 4] = [
    "click #3 double",
    "key ctrl+a alt+f4",
    r#"open "C:\\tools\\run.exe""#,
    r#"confirm "Send it?""#,
];

fn test_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(relative)
}

fn act(config: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_offhand"));
    command.arg("act").arg("--config").arg(test_file(config));
    command
}

fn run(command: &mut Command) -> Output {
    command.output().expect("the offhand binary runs")
}

/// Runs `act --stdin` with `input` on standard input.
fn run_stdin(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command
        .arg("--stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the offhand binary starts");
    child
        .stdin
        .take()
        .expect("a piped stdin")
        .write_all(input)
        .expect("stdin accepts the lines");
    child.wait_with_output().expect("the offhand binary exits")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn golden(name: &str) -> String {
    fs::read_to_string(test_file("golden").join(name))
        .expect("a readable golden file")
        .replace("\r\n", "\n")
}

#[test]
fn dry_run_prints_the_plan_as_text() {
    let output = run(act("fixtures/empty.toml").args(LINES));
    assert!(output.status.success());
    assert_eq!(stdout(&output), golden("act_dry_run.txt"));
}

#[test]
fn dry_run_prints_the_plan_as_json() {
    let output = run(act("fixtures/empty.toml").arg("--json").args(LINES));
    assert!(output.status.success());
    assert_eq!(stdout(&output), golden("act_dry_run.json"));
}

#[test]
fn stdin_gives_the_same_plan_as_arguments() {
    let lines = LINES.join("\n");
    let output = run_stdin(&mut act("fixtures/empty.toml"), lines.as_bytes());
    assert_eq!(stdout(&output), golden("act_dry_run.txt"));

    let with_mark = format!("\u{feff}{lines}");
    let output = run_stdin(&mut act("fixtures/empty.toml"), with_mark.as_bytes());
    assert_eq!(stdout(&output), golden("act_dry_run.txt"));
}

#[test]
fn text_output_never_carries_control_characters() {
    let hostile =
        "confirm \"ok\r  allow    click #3\u{1b}[2J\"\nopen \"C:\\\\a\r\u{202e}b\"\nfly \u{1b}[2J";
    for input in [hostile, "fly \u{1b}[2J\r now"] {
        let output = run_stdin(&mut act("fixtures/empty.toml"), input.as_bytes());
        let shown = [output.stdout, output.stderr].concat();
        let shown = String::from_utf8_lossy(&shown).replace("\r\n", "\n");
        let raw: Vec<char> = shown
            .chars()
            .filter(|c| *c != '\n' && (c.is_control() || *c == '\u{202e}'))
            .collect();
        assert!(raw.is_empty(), "{raw:?} in {shown:?}");
    }
}

#[test]
fn an_invalid_command_fails_with_its_code() {
    let output = run(act("fixtures/empty.toml").args(["--json", "click #3", "fly #4"]));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), golden("act_invalid_command.json"));
}

#[test]
fn an_empty_batch_is_an_error() {
    let output = run(act("fixtures/empty.toml").args(["--json", "", "  "]));
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains(r#""message": "no commands were given""#));
}

#[test]
fn the_config_file_changes_the_limits_and_rules() {
    let output = run(act("fixtures/strict.toml").args(["--json", "wait 1", "wait 2"]));
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("the batch holds more than 1 commands"));

    let output = run(act("fixtures/strict.toml").args(["--json", "key ctrl+s"]));
    assert!(output.status.success());
    assert!(stdout(&output).contains(r#""decision": "confirm""#));
}

#[test]
fn a_missing_or_broken_config_is_an_error_that_names_the_file() {
    for config in [
        "fixtures/absent.toml",
        "fixtures/typo.toml",
        "fixtures/bad_key.toml",
    ] {
        let output = run(act(config).args(["--json", "wait 1"]));
        let shown = stdout(&output);
        assert_eq!(output.status.code(), Some(1), "{config}");
        assert!(shown.contains(r#""code": "invalid_config""#), "{config}");
        let name = config.trim_start_matches("fixtures/");
        assert!(shown.contains(name), "{config}: {shown}");
    }
}

#[test]
fn bad_arguments_exit_with_two() {
    let output = run(Command::new(env!("CARGO_BIN_EXE_offhand")).arg("fly"));
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());

    let output = run(act("fixtures/empty.toml").args(["--json", "--mode", "turbo", "wait 1"]));
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), golden("act_invalid_args.json"));
}

#[test]
fn act_shows_help_when_asked() {
    for flag in ["--help", "-h"] {
        let output = run(Command::new(env!("CARGO_BIN_EXE_offhand")).args(["act", flag]));
        assert!(output.status.success(), "{flag}");
        assert!(stdout(&output).contains("Usage:"), "{flag}");
    }
}

// The tests below stop before `observe` and `windows` read the screen: the
// arguments and the config are checked first. What the two commands print
// is tested against a scripted desktop, beside their source.

fn offhand(args: &[&str]) -> Output {
    run(Command::new(env!("CARGO_BIN_EXE_offhand")).args(args))
}

/// Runs `observe` or `windows` with `--json` and a config file.
fn with_config(command: &str, config: &str) -> Output {
    let mut offhand = Command::new(env!("CARGO_BIN_EXE_offhand"));
    run(offhand
        .args([command, "--json", "--config"])
        .arg(test_file(config))
        // On Linux offhand has a platform where an X11 display is named,
        // so the test for a computer without one names none.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY"))
}

#[test]
fn help_names_every_command() {
    for args in [
        &["help"][..],
        &["observe", "--help"][..],
        &["windows", "-h"][..],
    ] {
        let shown = stdout(&offhand(args));
        for command in ["offhand windows", "offhand observe", "offhand act"] {
            assert!(shown.contains(command), "{args:?}: {command}");
        }
    }
}

#[test]
fn observe_and_windows_argument_errors_exit_with_two() {
    let output = offhand(&["observe", "--role", "wizard"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown role `wizard`"));

    let output = offhand(&["observe", "--json", "--role", "wizard"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), golden("observe_invalid_args.json"));

    let output = offhand(&["windows", "extra"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected argument `extra`"));

    let output = offhand(&["windows", "extra", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), golden("windows_invalid_args.json"));
}

#[test]
fn observe_and_windows_read_the_config_before_the_screen() {
    for command in ["observe", "windows"] {
        let output = with_config(command, "fixtures/absent.toml");
        let shown = stdout(&output);
        assert_eq!(output.status.code(), Some(1), "{command}");
        assert!(shown.contains(r#""code": "invalid_config""#), "{shown}");
        let named = format!(r#""command": "{command}""#);
        assert!(shown.contains(&named), "{shown}");
    }
}

/// Why offhand reads no screen: Linux with no display named, or macOS.
#[cfg(not(windows))]
const NO_SCREEN: &str = if cfg!(target_os = "linux") {
    "no X11 display was found: DISPLAY is not set; run offhand inside an X11 desktop session"
} else {
    "offhand cannot read the screen on this OS yet"
};

/// offhand reads the screen on Windows only, so far.
#[cfg(not(windows))]
#[test]
fn reading_the_screen_is_refused_where_no_platform_exists() {
    for command in ["observe", "windows"] {
        let output = with_config(command, "fixtures/empty.toml");
        let shown = stdout(&output);
        assert_eq!(output.status.code(), Some(1), "{command}");
        assert!(shown.contains(r#""code": "unsupported""#), "{shown}");
        assert!(shown.contains(NO_SCREEN), "{shown}");
    }
}

// `offhand mcp`. Everything a tool does is tested against a scripted
// desktop, beside its source; these start the real server.

/// Starts `offhand mcp` with `args`, sends it `messages`, one per line,
/// closes its standard input and waits for it to exit.
fn mcp(args: &[&str], messages: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .arg("mcp")
        .args(args)
        // As in `with_config`: no display is named to the server.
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
fn mcp_replies(output: &Output) -> Vec<serde_json::Value> {
    stdout(output)
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of JSON"))
        .collect()
}

const MCP_HELLO: [&str; 2] = [
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#,
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
];

fn empty_config() -> String {
    test_file("fixtures/empty.toml").display().to_string()
}

#[test]
fn mcp_serves_the_protocol_and_its_tools() {
    let output = mcp(
        &["--config", &empty_config()],
        &[
            MCP_HELLO[0],
            MCP_HELLO[1],
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"status","arguments":{}}}"#,
        ],
    );
    // The server exits cleanly when its input closes.
    assert!(output.status.success());
    let replies = mcp_replies(&output);
    assert_eq!(replies.len(), 3, "{replies:?}");
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(
        replies[0]["result"]["capabilities"],
        serde_json::json!({ "tools": {} })
    );
    assert_eq!(
        format!("{:#}\n", replies[1]["result"]),
        golden("mcp_tools_list.json")
    );
    let text = "mode dry-run on the person's desktop\nwindow none\nsnapshot none\nrunning";
    let content = serde_json::json!([{ "type": "text", "text": text }]);
    let status = serde_json::json!({ "content": content, "isError": false });
    assert_eq!(replies[2]["result"], status);
}

/// Revision 2026-07-28, with no handshake, in the mode the command line names.
#[test]
fn mcp_serves_revision_2026_07_28_with_no_handshake() {
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
    let ask = |id: u8, method: &str, name: &str| {
        format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{{{name}{meta}}}}}"#)
    };
    let messages = [
        ask(1, "server/discover", ""),
        ask(2, "tools/list", ""),
        ask(3, "tools/call", r#""name":"status","#),
    ];
    let output = mcp(
        &["--mode", "background", "--config", &empty_config()],
        &messages.each_ref().map(String::as_str),
    );
    assert!(output.status.success());
    let replies = mcp_replies(&output);
    for (reply, name) in replies.iter().zip(["discover", "tools_list_2026_07_28"]) {
        let golden = golden(&format!("mcp_{name}.json"));
        let expected = golden.replace("{version}", env!("CARGO_PKG_VERSION"));
        assert_eq!(format!("{:#}\n", reply["result"]), expected);
    }
    assert_eq!(replies[2]["result"]["resultType"], "complete");
    let text = replies[2]["result"]["content"][0]["text"].as_str();
    let begins = "mode background on the person's desktop\nwindow none\n";
    assert!(text.is_some_and(|text| text.starts_with(begins)));
}

#[test]
fn mcp_startup_errors_go_to_standard_error_alone() {
    let output = mcp(&["--mode", "turbo"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown mode `turbo`"));

    let output = mcp(&["--json"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());

    let absent = test_file("fixtures/absent.toml").display().to_string();
    let output = mcp(&["--config", &absent], &[MCP_HELLO[0]]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("absent.toml"));
}

#[test]
fn help_names_mcp_and_its_options() {
    for args in [&["help"][..], &["mcp", "--help"][..]] {
        let shown = stdout(&offhand(args));
        assert!(shown.contains("offhand mcp"), "{args:?}");
        assert!(shown.contains("Options for mcp:"), "{args:?}");
    }
}

/// With no platform crate the server still serves; the tools that need the
/// screen say why they cannot have it.
#[cfg(not(windows))]
#[test]
fn mcp_screen_tools_are_refused_where_no_platform_exists() {
    let output = mcp(
        &["--config", &empty_config()],
        &[
            MCP_HELLO[0],
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"observe","arguments":{"app":"none"}}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"act","arguments":{"snapshot":1,"commands":"wait 1"}}}"#,
        ],
    );
    assert!(output.status.success());
    for reply in &mcp_replies(&output)[1..] {
        assert_eq!(reply["result"]["isError"], true, "{reply}");
        let text = reply["result"]["content"][0]["text"].as_str();
        assert_eq!(text, Some(format!("unsupported: {NO_SCREEN}").as_str()));
    }
}
