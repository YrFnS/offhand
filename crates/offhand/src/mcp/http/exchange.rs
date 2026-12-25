//! Between the requests a client posts and the one input and output that the
//! session is served over: a message goes in as a line, and the line that
//! answers it is found by its id.
//!
//! A session has one client, as over standard input. The answer to
//! `initialize` gives it the name of the session, which every later request
//! of a revision with a handshake has to carry. A request of revision
//! 2026-07-28 has no handshake and carries none.

use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use super::request::Head;
use super::{Answer, Body};
use crate::mcp::{modern, protocol};

/// The header that holds the name of the session.
const SESSION: &str = "mcp-session-id";
/// The header that holds the revision the client speaks.
const VERSION: &str = "mcp-protocol-version";
/// The header of revision 2026-07-28 that names the method of the message.
const METHOD: &str = "mcp-method";

pub struct Exchange {
    /// What the session is called once a client has it.
    name: String,
    held: Mutex<Held>,
}

struct Held {
    /// The way into the session. None once its client ended it.
    lines: Option<Sender<Vec<u8>>>,
    /// Who waits for the answer to each request, by its id as JSON writes it.
    waiting: HashMap<String, Sender<Value>>,
    /// Whether a client was given the name of the session.
    given: bool,
}

impl Exchange {
    /// A session called `name`, with the input and the output to serve it
    /// over. The input ends when the client ends the session.
    pub fn new(name: String) -> (Arc<Self>, Input, Output) {
        let (lines, sent) = channel();
        let held = Held {
            lines: Some(lines),
            waiting: HashMap::new(),
            given: false,
        };
        let exchange = Arc::new(Self {
            name,
            held: Mutex::new(held),
        });
        let input = Input {
            sent,
            line: Vec::new(),
            at: 0,
        };
        let output = Output {
            exchange: Arc::clone(&exchange),
            line: Vec::new(),
        };
        (exchange, input, output)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends the session: its input is at its end once it has read what was
    /// posted before.
    pub fn end(&self) {
        self.held().lines = None;
    }

    /// Whether `head`, a `DELETE`, ends the session, or why not.
    pub fn ends(&self, head: &Head) -> Result<(), Answer> {
        let given = self.held().given;
        self.is_named(head, given)
    }

    /// The answer to the posted `body`. It waits for as long as the session
    /// takes over a request.
    pub fn post(&self, head: &Head, body: &[u8]) -> Answer {
        self.answer(head, body).unwrap_or_else(|refused| refused)
    }

    fn answer(&self, head: &Head, body: &[u8]) -> Result<Answer, Answer> {
        if body.trim_ascii().is_empty() {
            return Err(Answer::refused(400, "there is no message in the request"));
        }
        let request = match protocol::read(body) {
            Some(Ok(request)) => request,
            Some(Err(reply)) => {
                return Err(Answer {
                    status: 400,
                    headers: Vec::new(),
                    body: Body::Json(reply.to_string()),
                });
            }
            // Nobody waits for an answer to it, and the session does nothing
            // with it either.
            None => {
                self.is_named(head, self.held().given)?;
                return Ok(Answer {
                    status: 202,
                    headers: Vec::new(),
                    body: Body::None,
                });
            }
        };
        let opens = request.method == "initialize";
        let asked = modern::version(&request.params);
        spoken(head, &request.method, asked)?;
        if !opens && asked.is_none() {
            self.is_named(head, self.held().given)?;
        }
        let answer = self.ask(&request.id, line(body)?)?;
        let mut status = 200;
        let mut headers = Vec::new();
        if opens && answer.get("result").is_some() {
            // One client at a time gets this far: a second `initialize` has
            // an error for its answer.
            self.held().given = true;
            headers.push(("Mcp-Session-Id", self.name.clone()));
        }
        if answer["error"]["code"] == modern::UNSUPPORTED_VERSION {
            status = 400;
        }
        Ok(Answer {
            status,
            headers,
            body: Body::Json(answer.to_string()),
        })
    }

    /// Fails unless `head` names the session, once a client was `given` its
    /// name. Before that a request goes in, and is told what it lacks there.
    fn is_named(&self, head: &Head, given: bool) -> Result<(), Answer> {
        match head.one(SESSION)? {
            Some(name) if given && name == self.name => Ok(()),
            Some(_) => Err(Answer::refused(404, "there is no such session")),
            None if given => {
                let why = "send the `Mcp-Session-Id` that `initialize` was answered with";
                Err(Answer::refused(400, why))
            }
            None if head.method == "DELETE" => {
                Err(Answer::refused(404, "no client has begun the session"))
            }
            None => Ok(()),
        }
    }

    /// The session's answer to the request `id` that `line` holds.
    fn ask(&self, id: &Value, line: Vec<u8>) -> Result<Value, Answer> {
        let id = id.to_string();
        let (answer, answers) = channel();
        {
            let mut held = self.held();
            if held.waiting.contains_key(&id) {
                return Err(Answer::refused(400, "a request with that `id` still runs"));
            }
            let Some(lines) = &held.lines else {
                return Err(Answer::refused(404, "the session has ended"));
            };
            if lines.send(line).is_err() {
                return Err(Answer::refused(500, "the session broke down"));
            }
            held.waiting.insert(id, answer);
        }
        // The way back goes with the output, when the session ends.
        answers
            .recv()
            .map_err(|_| Answer::refused(500, "the session ended before it answered"))
    }
}

/// `body`, a message in JSON, as the one line it is to the session: compact
/// JSON has no line break in it.
fn line(body: &[u8]) -> Result<Vec<u8>, Answer> {
    let message: Result<Value, _> = serde_json::from_slice(body);
    let message = message.map_err(|_| Answer::refused(400, "the message is not JSON"))?;
    let line = message.to_string().into_bytes();
    // A number can be longer than it was written.
    if line.len() > protocol::MESSAGE_BYTES {
        return Err(Answer::refused(413, "the message is too long"));
    }
    Ok(line)
}

/// Fails when the headers of a request say another revision or another method
/// than its body: whoever judged it by the one would be told a lie by the
/// other. A client may leave them out.
fn spoken(head: &Head, method: &str, asked: Option<&str>) -> Result<(), Answer> {
    if let Some(version) = head.one(VERSION)? {
        let known = match asked {
            Some(asked) => version == asked,
            None => protocol::LEGACY.contains(&version),
        };
        // The first message has no revision agreed on yet.
        if !known && method != "initialize" {
            let why = format!(
                "`MCP-Protocol-Version` is not that of the message, or none this server speaks: \
                 {}, {}",
                modern::REVISION,
                protocol::LEGACY.join(", ")
            );
            return Err(Answer::refused(400, why));
        }
    }
    if head.one(METHOD)?.is_some_and(|named| named != method) {
        return Err(Answer::refused(
            400,
            "`Mcp-Method` is not the method of the message",
        ));
    }
    Ok(())
}

/// What the session reads: each posted message as one line.
pub struct Input {
    sent: Receiver<Vec<u8>>,
    line: Vec<u8>,
    /// How much of `line` was read.
    at: usize,
}

impl BufRead for Input {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.at == self.line.len() {
            // An error says that nobody can send any more: the end.
            self.line = self.sent.recv().unwrap_or_default();
            if !self.line.is_empty() {
                self.line.push(b'\n');
            }
            self.at = 0;
        }
        Ok(&self.line[self.at..])
    }

    fn consume(&mut self, amount: usize) {
        self.at = (self.at + amount).min(self.line.len());
    }
}

impl Read for Input {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let mut left = self.fill_buf()?;
        let read = left.read(into)?;
        self.consume(read);
        Ok(read)
    }
}

/// What the session writes: each line is the answer to one request.
pub struct Output {
    exchange: Arc<Exchange>,
    line: Vec<u8>,
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.line.extend_from_slice(bytes);
        while let Some(end) = self.line.iter().position(|byte| *byte == b'\n') {
            let rest = self.line.split_off(end + 1);
            let line = std::mem::replace(&mut self.line, rest);
            let answer: Value = serde_json::from_slice(&line)?;
            let waits = self
                .exchange
                .held()
                .waiting
                .remove(&answer["id"].to_string());
            // One that went away gets no answer.
            _ = waits.map(|waits| waits.send(answer));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Output {
    /// Nobody waits for a session that is over.
    fn drop(&mut self) {
        let mut held = self.exchange.held();
        held.lines = None;
        held.waiting.clear();
    }
}
