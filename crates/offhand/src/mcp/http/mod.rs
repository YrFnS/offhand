//! `offhand mcp --http <port>`: the same server for a client that asks over
//! HTTP (MCP's "Streamable HTTP"), on this computer alone.
//!
//! It is one server with one session, as over standard input: what a client
//! posts becomes a line of that input, and the line that answers it becomes
//! the answer. So every rule of a session holds as it is. The session ends
//! when its client ends it (`DELETE`), and offhand with it, as it does when
//! its standard input closes. A second client is answered as a second
//! `initialize` is.
//!
//! Who gets in (`gate`):
//! - It listens on 127.0.0.1 and on no other address, so no other computer
//!   reaches it.
//! - Every request has to carry the token (`token`), so no other person or
//!   program on this computer does. offhand makes it, keeps it in a file of
//!   the person's own and prints the name of that file, never the token.
//! - A page in the person's browser runs on this computer too. Its requests
//!   name the page in `Origin`, and with DNS rebinding the page's host in
//!   `Host`: both must be this server's own. No header that would let a page
//!   read an answer is ever sent.
//!
//! No crate serves it. What it reads is small and read strictly (`request`):
//! one request on each connection, with its length given ahead.

use std::io::{BufRead, Write};
use std::sync::Arc;

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::printable;

use crate::this_os;

mod door;
mod exchange;
mod gate;
mod request;
mod token;

#[cfg(test)]
mod exchange_tests;
#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod request_tests;
#[cfg(test)]
mod serve_tests;
#[cfg(test)]
mod token_tests;

/// The path of the one address that is served.
const PATH: &str = "/mcp";

/// What a request is answered with.
#[derive(Debug, PartialEq, Eq)]
struct Answer {
    status: u16,
    /// Headers beside those every answer has (see `door`).
    headers: Vec<(&'static str, String)>,
    /// A JSON-RPC message, or a sentence that says why there is none.
    body: Body,
}

#[derive(Debug, PartialEq, Eq)]
enum Body {
    Json(String),
    Text(String),
    None,
}

impl Answer {
    fn refused(status: u16, why: impl Into<String>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Body::Text(why.into()),
        }
    }

    fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }
}

/// Serves one session on `port`, or with 0 on one the system chooses, until
/// its client ends it. `session` serves over an input and an output, as over
/// the standard ones.
pub fn serve(
    port: u16,
    config: &Config,
    session: impl FnOnce(&mut dyn BufRead, &mut (dyn Write + Send)) -> Result<(), Error>,
) -> Result<(), Error> {
    let file = config.mcp.whole()?;
    let token = token::of(file, &this_os::random)?;
    let door = door::Door::open(port).map_err(|error| {
        Error::new(
            ErrorCode::Io,
            format!("offhand cannot listen on 127.0.0.1:{port}: {error}"),
        )
    })?;
    eprintln!(
        "offhand: serving one MCP session at http://127.0.0.1:{}{PATH} until its client ends it. \
         The client sends the header `Authorization: Bearer <token>`; the token is the text of {}",
        door.port(),
        printable(&file.display().to_string())
    );
    serve_at(door, token, &this_os::random, session)
}

fn serve_at(
    door: door::Door,
    token: token::Token,
    random: token::Random<'_>,
    session: impl FnOnce(&mut dyn BufRead, &mut (dyn Write + Send)) -> Result<(), Error>,
) -> Result<(), Error> {
    let (exchange, mut input, mut output) = exchange::Exchange::new(token::name(random)?);
    let gate = gate::Gate::new(door.port(), token);
    door.serve(
        Arc::new(move |head: &request::Head| gate.judge(head)),
        exchange,
    )?;
    session(&mut input, &mut output)
}
