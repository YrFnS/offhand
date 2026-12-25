//! The server over a real connection of this computer, with a scripted
//! desktop.

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use offhand_core::config::Config;
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use super::door::Door;
use super::serve_at;
use super::token::Token;
use crate::args::McpArgs;
use crate::mcp::protocol::MESSAGE_BYTES;
use crate::mcp::serve_session;
use crate::mcp::test_client::{hello, modern, request};
use crate::test_desktop::desktop;

const TOKEN: &str = "0123456789abcdef";
const LIMIT: Duration = Duration::from_secs(20);

struct Server {
    port: u16,
    runs: JoinHandle<Result<(), Error>>,
}

struct Reply {
    status: u16,
    head: String,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("{}", self.body))
    }

    fn header(&self, name: &str) -> Option<&str> {
        let lines = self.head.lines().filter_map(|line| line.split_once(": "));
        let mut named = lines.filter(|(own, _)| own.eq_ignore_ascii_case(name));
        named.next().map(|(_, value)| value)
    }
}

impl Server {
    fn start() -> Self {
        let door = Door::open(0).unwrap();
        let port = door.port();
        let random = |bytes: &mut [u8]| {
            bytes.fill(9);
            Ok(())
        };
        let runs = thread::spawn(move || {
            serve_at(door, Token::new(TOKEN), &random, |input, output| {
                let args = McpArgs {
                    mode: Some(Mode::Background),
                    ..McpArgs::default()
                };
                let make = |_: &Config, _| Ok((Box::new(desktop()) as _, None));
                let config = Config::default();
                serve_session(&args, None, &config, (input, output), make, |_, _| false)
            })
        });
        Self { port, runs }
    }

    fn open(&self) -> TcpStream {
        let stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.port).into(), LIMIT);
        let stream = stream.unwrap();
        stream.set_read_timeout(Some(LIMIT)).unwrap();
        stream
    }

    /// The head of a request of a client that may come in.
    fn head(&self, method: &str, more: &str) -> String {
        format!(
            "{method} /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {TOKEN}\r\n\
             Content-Type: application/json\r\nAccept: application/json, \
             text/event-stream\r\n{more}",
            self.port
        )
    }

    fn post(&self, more: &str, message: &Value) -> Reply {
        let body = message.to_string();
        let head = self.head("POST", more);
        self.sends(&format!(
            "{head}Content-Length: {}\r\n\r\n{body}",
            body.len()
        ))
    }

    fn sends(&self, text: &str) -> Reply {
        let mut stream = self.open();
        // One that is refused early may close before all of it went out.
        _ = stream.write_all(text.as_bytes());
        reply(stream)
    }
}

fn reply(mut stream: TcpStream) -> Reply {
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    let (head, body) = text
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("{text:?}"));
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    Reply {
        status,
        head: head.to_owned(),
        body: body.to_owned(),
    }
}

#[test]
fn a_client_with_the_token_has_a_session_until_it_ends_it() {
    let server = Server::start();
    let opened = server.post("", &hello());
    assert_eq!(opened.status, 200, "{}", opened.head);
    assert_eq!(opened.json()["result"]["serverInfo"]["name"], "offhand");
    let session = format!(
        "Mcp-Session-Id: {}\r\n",
        opened.header("mcp-session-id").unwrap()
    );
    // The body is all there is, with its length said.
    let length = opened.header("content-length").unwrap();
    assert_eq!(length, opened.body.len().to_string());
    // Nothing that would let a page of another site read it.
    assert!(!opened.head.to_ascii_lowercase().contains("access-control"));

    let told = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let told = server.post(&session, &told);
    assert_eq!((told.status, told.body.as_str()), (202, ""));
    let versioned = format!("{session}MCP-Protocol-Version: 2025-11-25\r\n");
    let call = json!({ "name": "observe", "arguments": { "app": "mail" } });
    let seen = server.post(&versioned, &request(1, "tools/call", call));
    assert_eq!(seen.status, 200, "{}", seen.body);
    let text = &seen.json()["result"]["content"][0]["text"];
    assert!(text.as_str().unwrap().contains("Hello from Ana"), "{text}");
    // The window it read is still the session's in the next request.
    let status = request(
        2,
        "tools/call",
        json!({ "name": "status", "arguments": {} }),
    );
    let status = server.post(&versioned, &status);
    assert!(status.body.contains("mail"), "{}", status.body);

    assert_eq!(server.post("", &hello()).json()["error"]["code"], -32600);
    let ended = server.sends(&format!("{}{session}\r\n", server.head("DELETE", "")));
    assert_eq!((ended.status, ended.body.as_str()), (204, ""));
    // And offhand with it, as when standard input closes.
    let begun = Instant::now();
    while !server.runs.is_finished() {
        assert!(begun.elapsed() < LIMIT, "the server goes on");
        thread::sleep(Duration::from_millis(5));
    }
    server.runs.join().unwrap().unwrap();
}

#[test]
fn a_client_of_the_newest_revision_needs_no_handshake() {
    let server = Server::start();
    let listed = server.post("", &modern(1, "tools/list", json!({})));
    assert_eq!(listed.status, 200);
    assert!(listed.body.contains("observe"), "{}", listed.body);
    let mut older = modern(2, "tools/list", json!({}));
    older["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = "2027-01-01".into();
    assert_eq!(server.post("", &older).status, 400);
}

#[test]
fn nobody_else_gets_an_answer_from_the_session() {
    let server = Server::start();
    let body = hello().to_string();
    let good = server.head(
        "POST",
        &format!("Content-Length: {}\r\n\r\n{body}", body.len()),
    );
    for (from, to, status) in [
        (TOKEN, "0123456789abcdee", 401),
        ("Authorization", "X-Authorization", 401),
        ("Host: 127.0.0.1", "Host: evil.example", 403),
        ("Accept:", "Origin: https://evil.example\r\nAccept:", 403),
        ("POST", "GET", 405),
        ("application/json\r\n", "text/plain\r\n", 415),
    ] {
        let reply = server.sends(&good.replacen(from, to, 1));
        assert_eq!(reply.status, status, "{to}: {}", reply.body);
        assert!(!reply.body.contains(TOKEN), "{}", reply.body);
    }
    // Nor did any of them begin the session.
    assert_eq!(server.sends(&good).status, 200);
}

/// An address of this computer's network would let other computers in.
#[test]
fn it_listens_on_this_computers_own_address_alone() {
    let server = Server::start();
    assert!(server.open().peer_addr().unwrap().ip().is_loopback());
    // 127.0.0.2 is this computer as well, and a listener on all addresses
    // would answer there.
    if cfg!(target_os = "linux") {
        let other = (Ipv4Addr::new(127, 0, 0, 2), server.port).into();
        let refused = TcpStream::connect_timeout(&other, LIMIT).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::ConnectionRefused);
    }
}

#[test]
fn a_body_is_as_long_as_it_says_and_no_longer_than_a_message() {
    let server = Server::start();
    let length = |length: usize, body: &str| {
        let head = server.head("POST", "");
        server.sends(&format!("{head}Content-Length: {length}\r\n\r\n{body}"))
    };
    assert_eq!(length(MESSAGE_BYTES + 1, "").status, 413);
    assert_eq!(length(2, "{}{}").status, 400);
    let body = hello().to_string();
    let head = server.head("POST", "Expect: 100-continue\r\n");
    let mut stream = server.open();
    let head = format!("{head}Content-Length: {}\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).unwrap();
    let mut told = [0; 25];
    stream.read_exact(&mut told).unwrap();
    assert_eq!(&told, b"HTTP/1.1 100 Continue\r\n\r\n");
    stream.write_all(body.as_bytes()).unwrap();
    assert_eq!(reply(stream).status, 200);
}

#[test]
fn one_connection_too_many_waits_for_another_to_end() {
    let server = Server::start();
    let silent: Vec<TcpStream> = (0..16).map(|_| server.open()).collect();
    thread::scope(|scope| {
        let waits = scope.spawn(|| server.post("", &hello()).status);
        thread::sleep(Duration::from_millis(300));
        assert!(!waits.is_finished(), "there is no limit");
        silent[7].shutdown(Shutdown::Both).unwrap();
        assert_eq!(waits.join().unwrap(), 200);
    });
}
