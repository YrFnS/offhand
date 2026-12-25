//! A stand-in for a model endpoint, for the tests of `own_key`: it listens
//! on a port of this computer's own address, keeps every request it is
//! sent, and gives each the next of the answers it was started with. No
//! test asks a real endpoint.

use std::collections::VecDeque;
use std::io::{Read, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::json;

/// What the stand-in does with one request.
pub(super) enum Answer {
    /// Writes these bytes and closes the connection.
    Says(Vec<u8>),
    /// Writes the first bytes, waits, writes the others and closes.
    Late(Vec<u8>, Duration, Vec<u8>),
    /// Reads the request, writes nothing and keeps the connection open.
    Holds,
}

impl Answer {
    /// An answer with the status line's `status`, as in `200 OK`, the
    /// header lines of `more`, and `body`.
    pub(super) fn with(status: &str, more: &[&str], body: &[u8]) -> Self {
        let mut head = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
             connection: close\r\n",
            body.len()
        );
        for line in more {
            head.push_str(line);
            head.push_str("\r\n");
        }
        head.push_str("\r\n");
        Self::Says([head.as_bytes(), body].concat())
    }

    /// A chat completion whose first choice says `reply`.
    pub(super) fn completion(reply: &str) -> Self {
        let body = json!({
            "id": "chatcmpl-1",
            "object": "chat.completion",
            "choices": [{
                "index": 0,
                "message": { "role": "assistant", "content": reply },
                "finish_reason": "stop",
            }],
        });
        Self::with("200 OK", &[], body.to_string().as_bytes())
    }
}

/// A stand-in that listens until the test program ends.
pub(super) struct Server {
    pub(super) port: u16,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Listens, and gives the requests that come `answers` in order. One
    /// that comes after the last is held.
    pub(super) fn new(answers: Vec<Answer>) -> Self {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer is free");
        let port = listener
            .local_addr()
            .expect("the port it listens on")
            .port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (kept, mut answers) = (Arc::clone(&requests), VecDeque::from(answers));
        thread::spawn(move || {
            let mut held = Vec::new();
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let request = request(&mut stream);
                kept.lock().expect("no test panics with it").push(request);
                match answers.pop_front() {
                    Some(Answer::Says(bytes)) => _ = stream.write_all(&bytes),
                    Some(Answer::Late(first, pause, rest)) => {
                        _ = stream.write_all(&first);
                        thread::sleep(pause);
                        _ = stream.write_all(&rest);
                    }
                    Some(Answer::Holds) | None => held.push(stream),
                }
            }
        });
        Self { port, requests }
    }

    /// The `harness.base_url` that names this stand-in.
    pub(super) fn base(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    /// Every request that came so far, each as the bytes it was sent.
    pub(super) fn requests(&self) -> Vec<String> {
        self.requests
            .lock()
            .expect("no test panics with it")
            .clone()
    }
}

/// A port of this computer's own address that nothing listens on: one that
/// was free a moment ago.
pub(super) fn closed_port() -> u16 {
    let gone = TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer is free");
    gone.local_addr().expect("the port it listened on").port()
}

/// One request off `stream`: its head, and as much of a body as the head's
/// `content-length` says.
fn request(stream: &mut impl Read) -> String {
    let (mut bytes, mut chunk) = (Vec::new(), [0_u8; 4096]);
    let head = loop {
        if let Some(end) = bytes.windows(4).position(|four| four == b"\r\n\r\n") {
            break end + 4;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return String::from_utf8_lossy(&bytes).into_owned(),
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
        }
    };
    let length = header(&String::from_utf8_lossy(&bytes[..head]), "content-length");
    let length = length.and_then(|length| length.parse().ok()).unwrap_or(0);
    while bytes.len() < head + length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The value of the header `name` in `request`, where it has one.
pub(super) fn header(request: &str, name: &str) -> Option<String> {
    let head = request.split("\r\n\r\n").next().unwrap_or_default();
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name)
            .then(|| value.trim().to_owned())
    })
}

/// The names of the headers of `request`, in lower case and in order of
/// the alphabet.
pub(super) fn header_names(request: &str) -> Vec<String> {
    let head = request.split("\r\n\r\n").next().unwrap_or_default();
    let names = head.lines().skip(1).filter_map(|line| line.split_once(':'));
    let mut names: Vec<String> = names.map(|(name, _)| name.to_ascii_lowercase()).collect();
    names.sort();
    names
}

/// The body of `request`.
pub(super) fn body(request: &str) -> &str {
    request.split_once("\r\n\r\n").map_or("", |(_, body)| body)
}
