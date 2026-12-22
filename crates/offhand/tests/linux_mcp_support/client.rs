//! The MCP client of the display tests: the built binary as `offhand mcp`,
//! spoken to over its standard input and output.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

/// What a tool call answered.
pub struct Reply {
    pub text: String,
    pub failed: bool,
    pub images: Vec<Vec<u8>>,
}

/// The server, spoken to over its standard input and output.
pub struct Mcp {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next: u64,
}

impl Drop for Mcp {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

impl Mcp {
    pub(super) fn start(mode: &str, config: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_offhand"))
            .args(["mcp", "--mode", mode, "--config"])
            .arg(config)
            .env_remove("WAYLAND_DISPLAY")
            // The list of agents is in the home folder: not in the person's.
            .env("HOME", env!("CARGO_TARGET_TMPDIR"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the offhand binary starts");
        let stdin = child.stdin.take().expect("a piped stdin");
        let out = child.stdout.take().expect("a piped stdout");
        let (sender, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                _ = sender.send(line);
            }
        });
        let mut server = Self {
            child,
            stdin,
            lines,
            next: 1,
        };
        let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "test", "version": "0"}});
        let id = server.send("initialize", hello);
        server.answer(id);
        server.write(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        server
    }

    fn write(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").expect("the server reads its input");
    }

    fn send(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next;
        self.next += 1;
        self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        id
    }

    fn answer(&mut self, id: u64) -> Value {
        let line = (self.lines.recv_timeout(Duration::from_secs(60))).expect("the server answers");
        let reply: Value = serde_json::from_str(&line).expect("a line of JSON");
        assert_eq!(reply["id"], id, "{reply}");
        reply
    }

    /// Sends a tool call and returns at once with its id, for a batch that
    /// the test acts beside.
    pub fn begin(&mut self, name: &str, arguments: Value) -> u64 {
        self.send("tools/call", json!({"name": name, "arguments": arguments}))
    }

    pub fn finish(&mut self, id: u64) -> Reply {
        let reply = self.answer(id);
        let result = &reply["result"];
        assert!(result.is_object(), "a result, not an error: {reply}");
        let items = result["content"].as_array().expect("content");
        let text = items.iter().find_map(|item| item["text"].as_str());
        let images = items.iter().filter(|item| item["type"] == "image");
        Reply {
            text: text.unwrap_or_default().to_owned(),
            failed: result["isError"] == true,
            images: images
                .map(|item| base64(item["data"].as_str().unwrap_or_default()))
                .collect(),
        }
    }

    pub fn call(&mut self, name: &str, arguments: Value) -> Reply {
        let id = self.begin(name, arguments);
        self.finish(id)
    }

    pub fn status(&mut self) -> String {
        self.call("status", json!({})).text
    }

    /// `observe` with `arguments`, read as JSON.
    pub fn observe(&mut self, arguments: Value) -> Seen {
        let mut arguments = arguments;
        arguments["json"] = json!(true);
        let reply = self.call("observe", arguments);
        assert!(!reply.failed, "observe: {}", reply.text);
        let data: Value = serde_json::from_str(&reply.text).expect("JSON from observe");
        Seen {
            number: data["number"].as_u64().expect("a snapshot number"),
            elements: data["snapshot"]["elements"]
                .as_array()
                .expect("elements")
                .clone(),
            reply,
        }
    }

    pub fn act(&mut self, number: u64, commands: &str) -> Reply {
        self.call("act", json!({"snapshot": number, "commands": commands}))
    }
}

/// One `observe`.
pub struct Seen {
    pub number: u64,
    pub elements: Vec<Value>,
    pub reply: Reply,
}

impl Seen {
    /// The id of the element of `role` named `name`.
    pub fn id(&self, role: &str, name: &str) -> u64 {
        let found = self
            .elements
            .iter()
            .find(|one| one["role"] == role && one["name"] == name);
        found
            .and_then(|one| one["id"].as_u64())
            .unwrap_or_else(|| panic!("no {role} {name:?} in {:?}", self.elements))
    }
}

fn base64(text: &str) -> Vec<u8> {
    let digit = |byte: u8| {
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
            .bytes()
            .position(|one| one == byte)
    };
    let mut out = Vec::new();
    let (mut bits, mut held) = (0u32, 0);
    for value in text.bytes().filter_map(digit) {
        bits = bits << 6 | value as u32;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
            bits &= (1 << held) - 1;
        }
    }
    out
}
