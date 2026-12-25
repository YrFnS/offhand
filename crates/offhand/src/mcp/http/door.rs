//! The one door to the server: 127.0.0.1, a thread for each connection, one
//! request on each, and a limit on how many there are and how long one takes
//! to say what it wants. `crates/core/tests/network_rules.rs` lets this file
//! listen; it opens no connection.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};

use super::exchange::Exchange;
use super::request::{self, Came, Head};
use super::{Answer, Body};
use crate::mcp::protocol::MESSAGE_BYTES;

/// The most connections that are open at a time: one more waits outside until
/// another is done. One client has one, and one more for a `stop` while a call
/// runs.
// shortcut: these are constants, no settings: no client of one person comes
// near the first, and on one computer the times are far more than is needed.
const OPEN: usize = 16;

/// The longest a request may take to arrive.
const ARRIVES: Duration = Duration::from_secs(10);

/// The longest one write of the answer may take.
const TAKES: Duration = Duration::from_secs(30);

/// How long, and how much of, what a refused client still sends is read after
/// the answer. A connection closed over what was not read takes the answer
/// with it.
const LINGERS: Duration = Duration::from_secs(1);
const LINGERS_BYTES: u64 = 2 * 1024 * 1024;

/// Judges a request by its head.
pub type Judge = dyn Fn(&Head) -> Result<(), Answer> + Send + Sync;

pub struct Door {
    listens: TcpListener,
    port: u16,
}

impl Door {
    /// Listens on `port` of this computer's own address, which no other
    /// computer reaches, or with 0 on a port the system chooses.
    pub fn open(port: u16) -> io::Result<Self> {
        let listens = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let port = listens.local_addr()?.port();
        Ok(Self { listens, port })
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    /// Answers requests on a thread of its own, for as long as offhand runs.
    pub fn serve(self, judge: Arc<Judge>, exchange: Arc<Exchange>) -> Result<(), Error> {
        let places = Arc::new(Places::default());
        let accepts = move || {
            loop {
                let place = Place::when_free(&places);
                // One that failed is gone; the next may come.
                let Ok((stream, _)) = self.listens.accept() else {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let (judge, exchange) = (Arc::clone(&judge), Arc::clone(&exchange));
                let answers = move || {
                    // A client that went away has nobody to tell.
                    _ = converse(&stream, judge.as_ref(), &exchange);
                    drop((stream, place));
                };
                // Without a thread the connection closes unanswered.
                _ = thread::Builder::new().spawn(answers);
            }
        };
        let started = thread::Builder::new()
            .name("http".to_owned())
            .spawn(accepts);
        started.map(drop).map_err(|error| {
            let message = format!("offhand cannot start a thread to listen on: {error}");
            Error::new(ErrorCode::Io, message)
        })
    }
}

/// How many connections are open.
#[derive(Default)]
struct Places {
    taken: Mutex<usize>,
    freed: Condvar,
}

/// One of the open connections, until it is dropped.
struct Place(Arc<Places>);

impl Place {
    fn when_free(places: &Arc<Places>) -> Self {
        let taken = places.taken.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = places.freed.wait_while(taken, |taken| *taken >= OPEN);
        *taken.unwrap_or_else(PoisonError::into_inner) += 1;
        Self(Arc::clone(places))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        *self.0.taken.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        self.0.freed.notify_one();
    }
}

/// A connection that is read until a moment and no longer, however slowly it
/// sends.
struct Until<'a>(&'a TcpStream, Instant);

impl Read for Until<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let left = self.1.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.0.set_read_timeout(Some(left))?;
        self.0.read(into)
    }
}

fn converse(stream: &TcpStream, judge: &Judge, exchange: &Exchange) -> io::Result<()> {
    stream.set_write_timeout(Some(TAKES))?;
    let mut input = Until(stream, Instant::now() + ARRIVES);
    let (head, begun) = match request::head(&mut input) {
        Ok(Came::Head(head, begun)) => (head, begun),
        Ok(Came::Refused(answer)) => return refuse(stream, &answer),
        Ok(Came::Nothing) => return Ok(()),
        Err(_) => return refuse(stream, &late()),
    };
    if let Err(answer) = judge(&head) {
        return refuse(stream, &answer);
    }
    if head.method == "DELETE" {
        if let Err(answer) = exchange.ends(&head) {
            return refuse(stream, &answer);
        }
        let answer = Answer {
            status: 204,
            headers: Vec::new(),
            body: Body::None,
        };
        // Told first: offhand ends with the session.
        let told = write(stream, &answer);
        exchange.end();
        return told;
    }
    match body(&head, begun, stream, &mut input) {
        Ok(Ok(body)) => write(stream, &exchange.post(&head, &body)),
        Ok(Err(answer)) => refuse(stream, &answer),
        Err(_) => refuse(stream, &late()),
    }
}

fn late() -> Answer {
    Answer::refused(408, "the request did not arrive in time")
}

/// The body that `head` announces, of which `begun` came with it.
fn body(
    head: &Head,
    mut begun: Vec<u8>,
    stream: &TcpStream,
    input: &mut dyn Read,
) -> io::Result<Result<Vec<u8>, Answer>> {
    let length = match head.length() {
        Ok(length) if length <= MESSAGE_BYTES => length,
        Ok(_) => {
            let why = format!("a message may hold at most {MESSAGE_BYTES} bytes");
            return Ok(Err(Answer::refused(413, why)));
        }
        Err(answer) => return Ok(Err(answer)),
    };
    if begun.len() > length {
        let why = "one request goes on each connection, and more came than its length says";
        return Ok(Err(Answer::refused(400, why)));
    }
    match head.one("expect") {
        Ok(None) => {}
        Ok(Some(wants)) if wants.eq_ignore_ascii_case("100-continue") => {
            (&*stream).write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
        Ok(Some(_)) => return Ok(Err(Answer::refused(417, "`Expect` is not known here"))),
        Err(answer) => return Ok(Err(answer)),
    }
    let at = begun.len();
    begun.resize(length, 0);
    input.read_exact(&mut begun[at..])?;
    Ok(Ok(begun))
}

/// Writes `answer` to a client that may still be sending.
fn refuse(stream: &TcpStream, answer: &Answer) -> io::Result<()> {
    write(stream, answer)?;
    stream.shutdown(Shutdown::Write)?;
    let rest = Until(stream, Instant::now() + LINGERS);
    io::copy(&mut rest.take(LINGERS_BYTES), &mut io::sink()).map(drop)
}

fn write(mut stream: &TcpStream, answer: &Answer) -> io::Result<()> {
    stream.write_all(&bytes(answer))?;
    stream.flush()
}

/// `answer` as it goes out. No header lets a page of another site read it.
fn bytes(answer: &Answer) -> Vec<u8> {
    let mut head = format!("HTTP/1.1 {} {}\r\n", answer.status, reason(answer.status));
    for (name, value) in &answer.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    let (kind, body) = match &answer.body {
        Body::Json(body) => ("application/json", body.as_str()),
        Body::Text(body) => ("text/plain; charset=utf-8", body.as_str()),
        Body::None => ("", ""),
    };
    if !kind.is_empty() {
        head.push_str(&format!("Content-Type: {kind}\r\n"));
    }
    // A 204 has no body, and no length either.
    if answer.status != 204 {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str(
        "Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
    );
    let mut bytes = head.into_bytes();
    bytes.extend_from_slice(body.as_bytes());
    bytes
}

const fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        406 => "Not Acceptable",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        417 => "Expectation Failed",
        431 => "Request Header Fields Too Large",
        505 => "HTTP Version Not Supported",
        _ => "Internal Server Error",
    }
}
