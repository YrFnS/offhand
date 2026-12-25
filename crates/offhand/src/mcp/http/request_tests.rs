//! Reading the head of a request.

use std::io::{self, Read};

use super::Answer;
use super::request::{Came, HEAD_BYTES, Head, head};

/// Gives `0` one piece at a time.
struct Pieces<'a>(Vec<&'a [u8]>);

impl Read for Pieces<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.0.is_empty() {
            return Ok(0);
        }
        let mut piece = self.0.remove(0);
        let read = piece.read(into)?;
        if !piece.is_empty() {
            self.0.insert(0, piece);
        }
        Ok(read)
    }
}

pub fn read(text: &str) -> Result<Head, Answer> {
    match head(&mut text.as_bytes()).unwrap() {
        Came::Head(head, _) => Ok(head),
        Came::Refused(answer) => Err(answer),
        Came::Nothing => panic!("{text:?} ends early"),
    }
}

fn status(text: &str) -> u16 {
    read(text).expect_err(text).status
}

#[test]
fn a_request_is_read_however_it_is_cut_into_pieces() {
    let text = b"POST /mcp HTTP/1.1\r\nHost: a:1\r\nContent-Length:  4 \r\n\r\n{\"a\"";
    for cut in 1..text.len() {
        let (one, two) = text.split_at(cut);
        let Came::Head(head, mut begun) = head(&mut Pieces(vec![one, two])).unwrap() else {
            panic!("cut at {cut}");
        };
        assert_eq!(
            (head.method.as_str(), head.target.as_str()),
            ("POST", "/mcp")
        );
        assert_eq!(head.one("host"), Ok(Some("a:1")));
        assert_eq!(head.length(), Ok(4));
        // What came with the head is the start of the body.
        if cut > text.len() - 4 {
            begun.extend_from_slice(two);
        }
        assert!(text.ends_with(&begun), "cut at {cut}: {begun:?}");
    }
}

#[test]
fn what_two_programs_could_read_in_two_ways_is_refused() {
    let with = |lines: &str| format!("POST /mcp HTTP/1.1\r\n{lines}\r\n\r\n");
    for lines in [
        "Host : a",
        " Host: a",
        "Host: a\r\n b",
        "Host",
        ": a",
        "Host: a\nOrigin: b",
        "Host: a\rb",
        "Host: a\0",
    ] {
        assert_eq!(status(&with(lines)), 400, "{lines:?}");
    }
    for first in [
        "",
        "POST /mcp",
        "POST  /mcp HTTP/1.1",
        "POST /mcp HTTP/1.1 more",
        "post /mcp HTTP/1.1",
        "POST /m\u{e9} HTTP/1.1",
    ] {
        assert_eq!(
            status(&format!("{first}\r\nHost: a\r\n\r\n")),
            400,
            "{first}"
        );
    }
    assert_eq!(status("GET / HTTP/1.0\r\n\r\n"), 505);
    let twice = read(&with("Origin: a\r\norigin: b")).unwrap();
    assert_eq!(twice.one("origin").unwrap_err().status, 400);
}

#[test]
fn the_length_of_a_body_is_one_number() {
    let length = |lines: &str| {
        let text = format!("POST /mcp HTTP/1.1\r\nHost: a\r\n{lines}\r\n\r\n");
        read(&text)
            .unwrap()
            .length()
            .map_err(|refused| refused.status)
    };
    assert_eq!(length("Content-Length: 12"), Ok(12));
    assert_eq!(length("X: y"), Err(411));
    assert_eq!(length("Transfer-Encoding: chunked"), Err(411));
    let both = "Content-Length: 1\r\nTransfer-Encoding: chunked";
    assert_eq!(length(both), Err(411));
    for bad in ["+1", "-1", "1, 1", "0x1", "", "99999999999999999999999"] {
        assert_eq!(length(&format!("Content-Length: {bad}")), Err(400), "{bad}");
    }
    let twice = "Content-Length: 1\r\nContent-Length: 1";
    assert_eq!(length(twice), Err(400));
}

#[test]
fn a_head_has_a_limit() {
    let long = "a".repeat(HEAD_BYTES);
    assert_eq!(status(&format!("GET / HTTP/1.1\r\nX: {long}\r\n\r\n")), 431);
    // One that never ends is not read on.
    assert_eq!(status(&long.repeat(3)), 431);
    let many = "X: y\r\n".repeat(200);
    assert_eq!(status(&format!("GET / HTTP/1.1\r\n{many}\r\n")), 431);
    assert!(matches!(
        head(&mut "GET / HT".as_bytes()),
        Ok(Came::Nothing)
    ));
}
