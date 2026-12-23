//! Two real `offhand mcp` processes that share one list, in a folder of
//! this test's own: what `offhand agents` says of them, `offhand stop` on
//! one of them, and what is left when they end, by themselves or killed.
//!
//! No tool here reads or acts on a window: the servers are asked for their
//! status and for calls they refuse. On Linux a server has a platform, and
//! so a place in the list, only where a display is, so this runs on Windows.

#![cfg(windows)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// The folder of the test, with a config file that puts the list in it.
struct Shared(PathBuf);

impl Drop for Shared {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

impl Shared {
    fn new(name: &str) -> Self {
        let name = format!("agents-{}-{name}", std::process::id());
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(&folder).expect("a folder for the test");
        let text = format!("[agents]\nfolder = '{}'\n", folder.join("list").display());
        fs::write(folder.join("config.toml"), text).expect("a config file");
        Self(folder)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_offhand"));
        command.args(args);
        command.arg("--config").arg(self.0.join("config.toml"));
        command
    }

    /// The `data` of `offhand <args> --json`, and whether it ended with 0.
    fn json(&self, args: &[&str]) -> (Value, bool) {
        let output = self.command(args).arg("--json").output();
        let output = output.expect("the offhand binary runs");
        let printed: Value = serde_json::from_slice(&output.stdout).expect("one JSON object");
        (printed["data"].clone(), output.status.success())
    }

    /// The number and the state of each agent in the list.
    fn agents(&self) -> Vec<(u64, String)> {
        let (data, _) = self.json(&["agents"]);
        let agents = data["agents"].as_array().expect("a list").iter();
        agents
            .map(|agent| {
                let state = agent["state"].as_str().expect("a state");
                (
                    agent["number"].as_u64().expect("a number"),
                    state.to_owned(),
                )
            })
            .collect()
    }

    /// Starts a server in background mode for the client called `client`.
    fn server(&self, client: &str) -> Server {
        let mut child = self
            .command(&["mcp", "--mode", "background"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the offhand binary starts");
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().expect("a piped stdout"));
        let mut server = Server {
            child,
            stdin,
            stdout,
        };
        let hello = json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": client, "version": "0" },
        });
        server.ask("initialize", hello);
        server
    }
}

/// One running server. Dropped, it is killed, if it did not end by itself.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Drop for Server {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

impl Server {
    fn ask(&mut self, method: &str, params: Value) -> Value {
        let request = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let stdin = self.stdin.as_mut().expect("it is not closed");
        writeln!(stdin, "{request}").expect("the server reads");
        let mut line = String::new();
        self.stdout
            .read_line(&mut line)
            .expect("the server answers");
        serde_json::from_str(&line).expect("a reply is JSON")
    }

    /// The text a tool answers with.
    fn call(&mut self, tool: &str, arguments: Value) -> String {
        let params = json!({ "name": tool, "arguments": arguments });
        let reply = self.ask("tools/call", params);
        let text = reply["result"]["content"][0]["text"].as_str();
        text.expect("a text").to_owned()
    }

    fn act(&mut self) -> String {
        self.call("act", json!({ "snapshot": 1, "commands": "wait 1" }))
    }

    /// Closes its standard input, which ends a server, and waits for it.
    fn end(mut self) {
        drop(self.stdin.take());
        let ended = self.child.wait().expect("the server ends");
        assert!(ended.success());
    }
}

fn is(number: u64, state: &str) -> (u64, String) {
    (number, state.to_owned())
}

#[test]
fn two_servers_see_each_other_and_one_is_stopped_by_its_number() {
    let shared = Shared::new("two");
    assert!(shared.agents().is_empty());
    let (mut first, mut second) = (shared.server("claude-code"), shared.server("codex"));
    let (data, _) = shared.json(&["agents"]);
    let wanted = |number: u64, server: &Server, client: &str, started: &Value| {
        // Its own by chance, so only its being there is checked.
        let id = &data["agents"][usize::try_from(number).expect("small") - 1]["id"];
        assert!(id.is_string(), "{data}");
        json!({
            "number": number, "id": id, "process": server.child.id(), "client": client,
            "mode": "background", "desktop": "person", "window": null, "state": "ready",
            "started": started,
        })
    };
    let started = |at: usize| &data["agents"][at]["started"];
    assert!(started(0).is_u64() && started(1).is_u64(), "{data}");
    let both = json!([
        wanted(1, &first, "claude-code", started(0)),
        wanted(2, &second, "codex", started(1)),
    ]);
    assert_eq!(data["agents"], both);
    assert!(
        second
            .call("status", json!({}))
            .contains("\nagent 2\nrunning")
    );

    // The second waits for its client and is stopped all the same.
    assert_eq!(
        shared.json(&["stop", "2"]),
        (json!({ "stopped": [2] }), true)
    );
    assert_eq!(shared.agents(), [is(1, "ready"), is(2, "stopped")]);
    let refused = "refused: the person stopped this session from outside, with `offhand stop`; \
                   no tool lifts that stop";
    assert!(second.act().starts_with(refused));
    assert!(second.call("resume", json!({})).starts_with(refused));
    assert!(second.act().starts_with(refused));
    assert!(
        second
            .call("status", json!({}))
            .contains("\nstopped by the person from outside")
    );
    // The first is as it was: this is what a call with no window answers.
    assert!(first.act().starts_with("stale_ref: no snapshot is current"));
    assert!(
        first
            .call("status", json!({}))
            .ends_with("\nagent 1\nrunning")
    );

    // A number nobody has is an error, and with `--all` none is not.
    assert!(!shared.json(&["stop", "7"]).1);
    second.end();
    assert_eq!(shared.agents(), [is(1, "ready")]);
    // The next one takes the number, and not the stop that went with it.
    let mut third = shared.server("cursor");
    assert!(
        third
            .call("status", json!({}))
            .contains("\nagent 2\nrunning")
    );
    third.end();
    first.end();
    assert!(shared.agents().is_empty());
    assert_eq!(
        shared.json(&["stop", "--all"]),
        (json!({ "stopped": [] }), true)
    );
}

#[test]
fn a_server_that_is_killed_is_gone_from_the_list() {
    let shared = Shared::new("killed");
    let (mut killed, other) = (shared.server("a"), shared.server("b"));
    assert_eq!(shared.agents(), [is(1, "ready"), is(2, "ready")]);
    // By its process id, as any program of the person's could.
    let pid = killed.child.id().to_string();
    let kill = Command::new("taskkill").args(["/F", "/PID", &pid]).output();
    assert!(kill.expect("taskkill runs").status.success());
    killed.child.wait().expect("it ended");
    assert_eq!(shared.agents(), [is(2, "ready")]);
    let next = shared.server("c");
    assert_eq!(shared.agents(), [is(1, "ready"), is(2, "ready")]);
    next.end();
    other.end();
    assert!(shared.agents().is_empty());
}

#[test]
fn a_server_that_cannot_be_listed_reads_and_says_that_it_does_not_act() {
    let shared = Shared::new("unlisted");
    fs::write(shared.0.join("list"), "a file where the folder should be").expect("a file");
    let mut server = shared.server("a");
    let status = server.call("status", json!({}));
    let said = "\nnot in the list of agents, so act runs no line that acts; the next such act \
                tries again (making the folder ";
    assert!(
        status.contains(said) && status.ends_with("\nrunning"),
        "{status}"
    );
    assert!(server.act().starts_with("stale_ref: "));
    server.end();
}
