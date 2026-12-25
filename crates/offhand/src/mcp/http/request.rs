//! One HTTP/1.1 request, read strictly and with a limit on all of it. What
//! two programs could read in two ways is refused: a header given twice, a
//! line break that is not `\r\n`, a length that is not one number, a body in
//! chunks. So nothing a browser or another program sends is taken for
//! something it did not say.

use std::io::{self, Read};

use super::Answer;

/// The most bytes a request may hold before its body.
// shortcut: a constant, far above what an MCP client sends (under 1 KB).
pub const HEAD_BYTES: usize = 16 * 1024;

/// The most headers it may have.
const HEADERS: usize = 100;

/// A request without its body.
#[derive(Debug, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    pub target: String,
    /// Each by its name in small letters.
    headers: Vec<(String, String)>,
}

impl Head {
    /// The value of the header `name`, in small letters. One that is there
    /// twice is refused: which of the two counts, no two programs agree on.
    pub fn one(&self, name: &str) -> Result<Option<&str>, Answer> {
        let mut named = self.headers.iter().filter(|(own, _)| own == name);
        match (named.next(), named.next()) {
            (Some((_, value)), None) => Ok(Some(value)),
            (None, _) => Ok(None),
            (Some(_), Some(_)) => Err(bad(format!("the header `{name}` is there twice"))),
        }
    }

    /// How many bytes the body has. It has to be said ahead.
    pub fn length(&self) -> Result<usize, Answer> {
        if self.one("transfer-encoding")?.is_some() {
            return Err(Answer::refused(411, "send `Content-Length` and no chunks"));
        }
        let Some(length) = self.one("content-length")? else {
            return Err(Answer::refused(411, "send `Content-Length`"));
        };
        // `parse` alone would take a `+` before the digits.
        let digits = length.bytes().all(|c| c.is_ascii_digit());
        let length = length.parse().ok().filter(|_| digits);
        length.ok_or_else(|| bad("`Content-Length` is no number"))
    }
}

fn bad(why: impl Into<String>) -> Answer {
    Answer::refused(400, why)
}

/// What came of reading a head.
pub enum Came {
    /// The head, and what of the body came with it.
    Head(Head, Vec<u8>),
    /// It is no request that is answered in any other way than this.
    Refused(Answer),
    /// Nothing was sent, or it ended before the head did.
    Nothing,
}

/// Reads from `input` up to the end of a request's head.
pub fn head(input: &mut dyn Read) -> io::Result<Came> {
    let mut read = Vec::new();
    let mut piece = [0_u8; 2048];
    loop {
        let got = input.read(&mut piece)?;
        if got == 0 {
            return Ok(Came::Nothing);
        }
        // The end may have come in two pieces.
        let from = read.len().saturating_sub(3);
        read.extend_from_slice(&piece[..got]);
        let end = read[from..].windows(4).position(|end| end == b"\r\n\r\n");
        let end = end.map(|end| from + end);
        if end.unwrap_or(read.len()) > HEAD_BYTES {
            let why = format!("a request may hold at most {HEAD_BYTES} bytes before its body");
            return Ok(Came::Refused(Answer::refused(431, why)));
        }
        if let Some(end) = end {
            let body = read.split_off(end + 4);
            return Ok(match parse(&read[..end]) {
                Ok(head) => Came::Head(head, body),
                Err(refused) => Came::Refused(refused),
            });
        }
    }
}

/// The head in `bytes`, which end before the empty line.
fn parse(bytes: &[u8]) -> Result<Head, Answer> {
    let text = std::str::from_utf8(bytes).map_err(|_| bad("the headers are not text"))?;
    let mut lines = text.split("\r\n");
    // `split` gives one piece at least.
    let first = lines.next().unwrap_or_default();
    let plain = |c: char| c.is_ascii_graphic();
    let mut words = first.split(' ');
    let (method, target, version) = match (words.next(), words.next(), words.next(), words.next()) {
        (Some(method), Some(target), Some(version), None) => (method, target, version),
        _ => return Err(bad("the first line is no request")),
    };
    let named = !method.is_empty() && method.bytes().all(|c| c.is_ascii_uppercase());
    if !named || target.is_empty() || !target.chars().all(plain) {
        return Err(bad("the first line is no request"));
    }
    if version != "HTTP/1.1" {
        return Err(Answer::refused(505, "this server speaks HTTP/1.1"));
    }
    let mut headers = Vec::new();
    for line in lines {
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| bad("a header has no `:`"))?;
        let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
        // A line that goes on from the one before starts with a blank.
        if name.is_empty() || !name.chars().all(token) {
            return Err(bad("a header has a name that is none"));
        }
        let value = value.trim_matches([' ', '\t']);
        if value.chars().any(|c| c.is_control() && c != '\t') {
            return Err(bad(format!(
                "the header `{name}` holds a control character"
            )));
        }
        if headers.len() == HEADERS {
            return Err(Answer::refused(431, "the request has too many headers"));
        }
        headers.push((name.to_ascii_lowercase(), value.to_owned()));
    }
    Ok(Head {
        method: method.to_owned(),
        target: target.to_owned(),
        headers,
    })
}
