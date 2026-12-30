//! The two pages of `own_page_keys`, and the thread that serves them on
//! this computer alone: keys go to a page only at an address `open` goes to
//! unasked, which a file's is not.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many times the sites of this process were asked for anything: a
/// browser that showed a page asked for it.
pub static ASKED: AtomicUsize = AtomicUsize::new(0);

/// The page the session works on. It notes every key it is given, with
/// the modifiers the browser took as held, and how many characters its
/// password field holds.
const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand page keys</title></head>
<body>
  <p><input type="text" aria-label="Field"></p>
  <p><input type="text" aria-label="Second"></p>
  <p><input type="password" aria-label="Secret"></p>
  <p><input type="text" aria-label="Jumper"></p>
  <p><button>Press me</button></p>
  <p><select aria-label="Choice"><option>apple</option><option>salt</option><option>sun</option></select></p>
  <p><a href="/other" target="_blank">Other tab</a></p>
  <p><iframe title="Frame" srcdoc="<input type='text' aria-label='Inner'>"></iframe></p>
  <p id="keys">keys:</p>
  <p id="count">secret holds 0 characters</p>
  <script>
    const of = (name) => document.querySelector("[aria-label=" + name + "]");
    const keys = document.getElementById("keys");
    // A modifier the browser takes to be held is noted before the key.
    const held = (e) => (e.ctrlKey ? "ctrl+" : "") + (e.altKey ? "alt+" : "")
      + (e.shiftKey ? "shift+" : "") + (e.metaKey ? "meta+" : "");
    document.addEventListener("keydown", (e) => {
      keys.textContent += " " + held(e) + e.key + "@" + (e.target.getAttribute("aria-label") || e.target.tagName);
    });
    // A character is noted only when it came with a modifier.
    document.addEventListener("keypress", (e) => {
      if (held(e)) keys.textContent += " ~" + held(e) + e.key;
    });
    document.querySelector("button").addEventListener("click", () => {
      keys.textContent += " [pressed]";
    });
    of("Secret").addEventListener("input", () => {
      document.getElementById("count").textContent =
        "secret holds " + of("Secret").value.length + " characters";
    });
    // Hands the keyboard on the moment it gets it.
    of("Jumper").addEventListener("focus", () => of("Second").focus());
  </script>
</body>
</html>
"##;

/// The page a link of `PAGE` opens in a tab of its own, in front. Its
/// field takes the keyboard as the page loads, and it notes its keys too.
const OTHER: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand other tab</title></head>
<body>
  <p><input type="text" aria-label="Front" autofocus></p>
  <p id="keys">front keys:</p>
  <script>
    document.addEventListener("keydown", (e) => {
      document.getElementById("keys").textContent += " " + e.key;
    });
  </script>
</body>
</html>
"##;

/// Serves `PAGE` at `/` and `OTHER` at `/other` on a port of this
/// computer's own address, to this computer alone, until the test's
/// process ends. Gives the address of `PAGE`.
pub fn serve() -> String {
    serve_titled("offhand page keys")
}

/// `serve`, with `title` in the place of the title of `PAGE`.
pub fn serve_titled(title: &str) -> String {
    let titled = PAGE.replace("offhand page keys", title);
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer is free");
    let port = listener.local_addr().expect("the port is known").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            // The first line names the page; the rest is read to its end,
            // an empty line, and not looked at.
            let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
            let asked = lines.next().unwrap_or_default();
            // A connection a browser opens ahead and asks nothing on is none.
            ASKED.fetch_add(usize::from(!asked.is_empty()), Ordering::Relaxed);
            lines.take_while(|line| !line.is_empty()).for_each(drop);
            let page = if asked.contains(" /other ") {
                OTHER
            } else {
                &titled
            };
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n";
            let length = page.len();
            let answer =
                format!("{head}Content-Length: {length}\r\nConnection: close\r\n\r\n{page}");
            _ = stream.write_all(answer.as_bytes());
        }
    });
    format!("http://127.0.0.1:{port}/")
}
