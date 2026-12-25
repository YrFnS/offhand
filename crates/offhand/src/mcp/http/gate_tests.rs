//! Who is let in.

use super::Answer;
use super::gate::Gate;
use super::request_tests::read;
use super::token::Token;

/// The headers of a request that is let in.
const GOOD: [(&str, &str); 4] = [
    ("Host", "127.0.0.1:7878"),
    ("Authorization", "Bearer secret0"),
    ("Content-Type", "application/json"),
    ("Accept", "application/json, text/event-stream"),
];

/// What `GOOD` is judged as with `name` set to `value`, or left out.
fn judged(first: &str, name: &str, value: Option<&str>) -> Result<(), Answer> {
    let mut text = format!("{first} HTTP/1.1\r\n");
    let good = GOOD.iter().filter(|(own, _)| *own != name);
    for (name, value) in good.copied().chain(value.map(|value| (name, value))) {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    let gate = Gate::new(7878, Token::new("secret0"));
    gate.judge(&read(&format!("{text}\r\n")).unwrap())
}

fn status(first: &str, name: &str, value: Option<&str>) -> u16 {
    judged(first, name, value).map_or_else(|refused| refused.status, |()| 200)
}

#[test]
fn a_page_of_another_site_does_not_get_in() {
    let host = |host| status("POST /mcp", "Host", host);
    assert_eq!(host(Some("127.0.0.1:7878")), 200);
    assert_eq!(host(Some("LocalHost:7878")), 200);
    // With DNS rebinding the page's own name leads to this computer.
    for other in [
        "evil.example:7878",
        "127.0.0.1.evil.example:7878",
        "localhost.evil.example:7878",
        "evil.example",
        "127.0.0.1",
        "127.0.0.1:80",
        "127.0.0.1:07878",
        "0.0.0.0:7878",
        "[::1]:7878",
        "user@localhost:7878",
        "",
    ] {
        assert_eq!(host(Some(other)), 403, "{other}");
    }
    assert_eq!(host(None), 403);
    let origin = |origin| status("POST /mcp", "Origin", Some(origin));
    assert_eq!(origin("http://localhost:7878"), 200);
    for other in [
        "https://evil.example",
        "null",
        "",
        "http://localhost:3000",
        "http://localhost",
        "https://localhost:7878",
        "http://localhost:7878.evil.example",
    ] {
        assert_eq!(origin(other), 403, "{other}");
    }
}

#[test]
fn nobody_gets_in_without_the_token() {
    let sent = |sent| status("POST /mcp", "Authorization", sent);
    assert_eq!(sent(Some("Bearer secret0")), 200);
    assert_eq!(sent(Some("bearer secret0")), 200);
    for other in [
        "Bearer secret1",
        "Bearer secret",
        "Bearer secret00",
        "Bearer  secret0",
        "Bearer ",
        "Bearer",
        "Basic secret0",
        "secret0",
        "",
    ] {
        assert_eq!(sent(Some(other)), 401, "{other}");
    }
    let refused = judged("POST /mcp", "Authorization", None).unwrap_err();
    assert_eq!(refused.status, 401);
    let asks = ("WWW-Authenticate", "Bearer".to_owned());
    assert_eq!(refused.headers, [asks]);
    // Without it nothing is said of what else there is.
    for first in ["GET /mcp", "POST /other", "OPTIONS /mcp"] {
        assert_eq!(status(first, "Authorization", None), 401, "{first}");
        assert_eq!(status(first, "Origin", Some("https://a.example")), 403);
    }
}

#[test]
fn it_takes_json_on_one_path() {
    let plain = |first: &str| status(first, "X", None);
    assert_eq!(plain("DELETE /mcp"), 200);
    for other in ["/", "/mcp/", "/mcp?a", "http://127.0.0.1:7878/mcp"] {
        assert_eq!(plain(&format!("POST {other}")), 404, "{other}");
    }
    for other in ["GET", "OPTIONS", "PUT"] {
        assert_eq!(plain(&format!("{other} /mcp")), 405, "{other}");
    }
    let kind = |kind| status("POST /mcp", "Content-Type", kind);
    assert_eq!(kind(Some("Application/JSON; charset=utf-8")), 200);
    // What a page can send unasked is one of these.
    for other in ["text/plain", "application/x-www-form-urlencoded", ""] {
        assert_eq!(kind(Some(other)), 415, "{other}");
    }
    assert_eq!(kind(None), 415);
    let taken = |taken| status("POST /mcp", "Accept", taken);
    assert_eq!((taken(None), taken(Some("*/*;q=0.1"))), (200, 200));
    assert_eq!(taken(Some("text/event-stream")), 406);
}
