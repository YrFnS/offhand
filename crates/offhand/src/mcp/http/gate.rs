//! Who is let in, judged by a request's head alone: nothing of a body is read
//! before its sender has shown the token.

use super::request::Head;
use super::token::Token;
use super::{Answer, PATH};

/// The names this computer has for itself, as a client may write the host.
const HOSTS: [&str; 2] = ["127.0.0.1", "localhost"];

pub struct Gate {
    port: u16,
    token: Token,
}

impl Gate {
    pub const fn new(port: u16, token: Token) -> Self {
        Self { port, token }
    }

    /// Why the request is not let in, if it is not. The host and the page it
    /// comes from are judged first: a page learns nothing of the token, not
    /// even that one is asked for.
    pub fn judge(&self, head: &Head) -> Result<(), Answer> {
        if !head.one("host")?.is_some_and(|host| self.is_own(host)) {
            return Err(Answer::refused(403, "`Host` is not this server"));
        }
        let own = |origin: &str| {
            let host = origin.strip_prefix("http://");
            host.is_some_and(|host| self.is_own(host))
        };
        if head.one("origin")?.is_some_and(|origin| !own(origin)) {
            return Err(Answer::refused(403, "`Origin` is another site"));
        }
        let sent = head.one("authorization")?.and_then(|sent| {
            let (scheme, token) = sent.split_once(' ')?;
            scheme.eq_ignore_ascii_case("bearer").then_some(token)
        });
        if !sent.is_some_and(|sent| self.token.is(sent)) {
            let why = "send the token of this server as `Authorization: Bearer <token>`";
            return Err(Answer::refused(401, why).with("WWW-Authenticate", "Bearer"));
        }
        if head.target != PATH {
            return Err(Answer::refused(404, format!("the one path here is {PATH}")));
        }
        if !matches!(head.method.as_str(), "POST" | "DELETE") {
            let why = "this server takes POST, and DELETE to end the session; it sends nothing \
                       unasked, so there is no stream to GET";
            return Err(Answer::refused(405, why).with("Allow", "POST, DELETE"));
        }
        if head.method == "POST" {
            types(head)?;
        }
        Ok(())
    }

    /// Whether `host` is this server with its port. A web page's own host is
    /// what `Host` holds when its name was made to lead here.
    fn is_own(&self, host: &str) -> bool {
        // A client leaves out the port that `http` has by itself.
        let (name, port) = host.split_once(':').unwrap_or((host, "80"));
        port == self.port.to_string() && HOSTS.iter().any(|own| name.eq_ignore_ascii_case(own))
    }
}

/// What is sent has to be JSON, and JSON has to be what is taken back.
fn types(head: &Head) -> Result<(), Answer> {
    let kind = |value: &str| {
        let kind = value.split(';').next().unwrap_or_default();
        kind.trim().to_ascii_lowercase()
    };
    if head.one("content-type")?.map(kind).as_deref() != Some("application/json") {
        return Err(Answer::refused(
            415,
            "send `Content-Type: application/json`",
        ));
    }
    let json = |kind: String| matches!(kind.as_str(), "application/json" | "application/*" | "*/*");
    let taken = |value: &str| value.split(',').any(|value| json(kind(value)));
    if head.one("accept")?.is_some_and(|value| !taken(value)) {
        return Err(Answer::refused(406, "accept `application/json`"));
    }
    Ok(())
}
