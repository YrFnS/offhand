//! Enforces "No telemetry" in `AGENTS.md`: offhand's own code, tests
//! included, names no network API, but for the one file that asks the
//! model endpoint a person named (`CLIENT_FILE`). `deny.toml` holds the
//! same rule for the crates offhand depends on.

use std::fs;
use std::path::{Path, PathBuf};

/// Files that may name a network API of std's, as paths from the workspace
/// root with `/` between folders, each with its reason beside it. None of
/// these opens a connection to another computer.
const ALLOWED: [&str; 10] = [
    // Listens as a stand-in X server on a Unix socket in a temporary folder,
    // for `offhand doctor`'s probes of a server that lacks something.
    "crates/linux/src/acting_tests.rs",
    // Listens as a D-Bus bus on a Unix socket in a temporary folder, and on
    // TCP for the connection no bus address may make offhand open.
    "crates/linux/src/bus_tests.rs",
    // Linux: opens the Unix socket of this computer's own X server or D-Bus
    // bus. Its test holds it to Unix socket names.
    "crates/linux/src/local.rs",
    // Listens on TCP, for what offhand must never open, and as an X server.
    "crates/linux/src/local_tests.rs",
    // `offhand mcp --http`: listens on 127.0.0.1 for a client with its token,
    // and opens nothing. The test is that client.
    "crates/offhand/src/mcp/http/door.rs",
    "crates/offhand/src/mcp/http/serve_tests.rs",
    // A test's stand-in for a model endpoint: listens on this computer's own
    // address for the requests of `CLIENT_FILE`, and opens no connection.
    "crates/offhand/src/run/own_key_server.rs",
    // Listens on TCP for the connection the binary must never open.
    "crates/offhand/tests/linux_local.rs",
    // Windows: `offhand allow` tells offhands of this computer of the person's
    // yes, over a named pipe that refuses every other computer.
    "crates/windows/src/ahead.rs",
    // Windows, a test run by hand: listens on this computer's own address
    // and serves two pages to the browser the test starts.
    "crates/windows/tests/own_page_site/mod.rs",
];

/// The one file that opens a connection to another computer: `offhand run`
/// and `offhand models` ask the HTTP endpoint the person named in the
/// config file, and the first sends it the window's text (`PLAN.md`, Decisions: HTTP client). It alone may name
/// `CLIENT`, and it is held to every other name below, std's included: it
/// opens no socket of its own.
const CLIENT_FILE: &str = "crates/offhand/src/run/own_key.rs";

/// The HTTP client, as code names its crate. No other file names it, the
/// files in `ALLOWED` included, and `deny.toml` lets no crate but the
/// binary depend on it.
const CLIENT: &str = "ureq";

/// Every line of `CLIENT_FILE` whose code makes a name visible to another
/// file: the model and how it is made, neither with the client in what it
/// takes or gives. A re-export of the client (`pub(super) use`), or an item
/// that hands it out, is one more such line. What a rule on the text cannot
/// hold: a trait the file implements for its type has methods with no
/// `pub`, and one of them could hand the client out to a file that never
/// names it. Review holds that, and `deny.toml` holds the crates.
const CLIENT_FILE_VISIBLE: [&str; 4] = [
    "pub struct OwnKey {",
    "pub fn new(",
    "pub fn models(&self) -> Result<Vec<String>, ModelError> {",
    "pub fn first_word(&mut self) -> Result<(Duration, bool), ModelError> {",
];

/// Names that open or address a network connection: std's, and the Windows
/// API folders `Networking` (sockets, HTTP) and `Pipes`. `net` is the module
/// itself, so `use std::{fs, net}` and another crate's `net` module count too.
const NETWORK_NAMES: [&str; 11] = [
    "net",
    "TcpStream",
    "TcpListener",
    "IpAddr",
    "Ipv4Addr",
    "Ipv6Addr",
    "UnixStream",
    "UnixListener",
    "UnixDatagram",
    "Networking",
    "Pipes",
];

/// x11rb's own ways to an X server, as its version 0.14.0 has them. Each
/// takes a display name or a host and opens the connection itself, over TCP
/// where the name says so, or turns a display name into the host and port
/// to open: `x11rb::connect`, `RustConnection::connect`, `DefaultStream`
/// with its `connect`, `XCBConnection` with its `connect` in `xcb_ffi`, and
/// the parser `parse_display` with what it gives. Each is a whole name, so
/// `connect_to_stream_with_auth_info`, which takes a stream offhand opened,
/// is none of them, and neither is `connection` or `disconnect`. No file
/// names one, the files in `ALLOWED` included: the one of them that opens a
/// Unix socket does so with std, by `connect_addr`.
const X11RB_NAMES: [&str; 9] = [
    "connect",
    "DefaultStream",
    "XCBConnection",
    "xcb_ffi",
    "parse_display",
    "parse_display_with_file_exists_callback",
    "ParsedDisplay",
    "connect_instruction",
    "ConnectAddress",
];

/// zbus's own ways to a bus, as its version 6.7.0 has them. Each opens the
/// connection itself from a bus address, over TCP where the address says
/// so, or is what such a connection is held as: `Transport`, which an
/// address is parsed into and which opens it; `ibus`, which asks a program
/// for an address and opens it; `tcp_stream`, which takes a TCP stream;
/// `MessageStream` and `build_message_stream`, a connection's messages.
/// `Connection::session`, `Connection::system` and `Builder::address` open
/// one too, and their names are words offhand uses for other things. They
/// and all of the above are in zbus's `comms` feature, which offhand builds
/// without: `crates/linux/src/bus_tests.rs` holds the workspace to that.
/// No file names one, the files in `ALLOWED` included.
const ZBUS_NAMES: [&str; 5] = [
    "Transport",
    "ibus",
    "tcp_stream",
    "MessageStream",
    "build_message_stream",
];

/// True for a name that opens a connection through a crate offhand depends
/// on, which no file may name.
fn is_crates_own_way(word: &str) -> bool {
    X11RB_NAMES.contains(&word) || ZBUS_NAMES.contains(&word)
}

/// True for a listed name and for any name with `socket` in it, which covers
/// `UdpSocket`, `ToSocketAddrs`, `SocketAddr` and the C socket calls.
fn is_network_name(word: &str) -> bool {
    NETWORK_NAMES.contains(&word)
        || is_crates_own_way(word)
        || word.to_ascii_lowercase().contains("socket")
}

/// The length of the block comment `rest` starts with. They nest.
fn block_comment(rest: &[char]) -> usize {
    let (mut depth, mut at) = (0_usize, 0);
    while at < rest.len() {
        match &rest[at..] {
            ['/', '*', ..] => (depth, at) = (depth + 1, at + 2),
            ['*', '/', ..] if depth == 1 => return at + 2,
            ['*', '/', ..] => (depth, at) = (depth - 1, at + 2),
            _ => at += 1,
        }
    }
    rest.len()
}

/// The length of the string `rest` starts with, up to the first quote that
/// no backslash escapes.
fn string(rest: &[char]) -> usize {
    let mut at = 1;
    while at < rest.len() {
        match rest[at] {
            '\\' => at += 2,
            '"' => return at + 1,
            _ => at += 1,
        }
    }
    rest.len()
}

/// The length of the raw string `rest` starts with: `r`, some `#`, a quote,
/// and on to a quote with as many `#` after it. 0 for `r#name`, which is a
/// name and not a string.
fn raw_string(rest: &[char]) -> usize {
    let hashes = |from: usize| rest[from..].iter().take_while(|&&c| c == '#').count();
    let opening = hashes(1);
    if rest.get(1 + opening) != Some(&'"') {
        return 0;
    }
    (2 + opening..rest.len())
        .find(|&at| rest[at] == '"' && hashes(at + 1) >= opening)
        .map_or(rest.len(), |at| at + 1 + opening)
}

/// The length of the comment, string or character literal `rest` starts
/// with, or 0 when it starts with code. `'a` alone is a lifetime: code.
fn not_code(rest: &[char]) -> usize {
    let up_to = |end: char, from: usize| {
        let found = rest[from..].iter().position(|&c| c == end);
        found.map_or(rest.len(), |at| from + at)
    };
    match rest {
        ['/', '/', ..] => up_to('\n', 0),
        ['/', '*', ..] => block_comment(rest),
        ['"', ..] => string(rest),
        ['r', '"' | '#', ..] => raw_string(rest),
        ['\'', '\\', _, ..] => (up_to('\'', 3) + 1).min(rest.len()),
        ['\'', _, '\'', ..] => 3,
        _ => 0,
    }
}

/// `text` with every comment, string and character literal blanked, so that
/// a name counts only where it is code. Line breaks stay where they were.
fn code_only(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut code = String::new();
    let mut at = 0;
    while at < chars.len() {
        let skipped = not_code(&chars[at..]);
        if skipped == 0 {
            code.push(chars[at]);
            at += 1;
        } else {
            code.push(' ');
            code.extend(chars[at..at + skipped].iter().filter(|&&c| c == '\n'));
            at += skipped;
        }
    }
    code
}

/// The numbers, from 1, of the lines of `text` whose code has a name that
/// `named` is true for.
fn lines_naming(text: &str, named: fn(&str) -> bool) -> Vec<usize> {
    let name = |c: char| c.is_alphanumeric() || c == '_';
    code_only(text)
        .lines()
        .enumerate()
        .filter(|(_, line)| line.split(|c| !name(c)).any(named))
        .map(|(index, _)| index + 1)
        .collect()
}

/// The numbers, from 1, of the lines of `text` whose code names a network
/// API.
fn network_lines(text: &str) -> Vec<usize> {
    lines_naming(text, is_network_name)
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the core crate sits two folders below the workspace root")
        .to_path_buf()
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a readable source folder") {
        let path = entry.expect("a readable folder entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                rust_files(&path, found);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_rust_file_names_a_network_api() {
    let root = workspace();
    let mut paths = Vec::new();
    rust_files(&root.join("crates"), &mut paths);
    assert!(!paths.is_empty(), "no Rust files under crates");
    let (mut found, mut client_named) = (Vec::new(), false);
    for path in paths {
        let shown = path
            .strip_prefix(&root)
            .expect("a file under the workspace root")
            .to_string_lossy()
            .replace('\\', "/");
        // A file in ALLOWED may name std's network API, and is held to
        // x11rb's and zbus's names like every other: none opens a
        // connection through either.
        let named: fn(&str) -> bool = if ALLOWED.contains(&shown.as_str()) {
            is_crates_own_way
        } else {
            is_network_name
        };
        let text = fs::read_to_string(&path).expect("a readable source file");
        let lines: Vec<&str> = text.lines().collect();
        // A name put after the last line: finding it shows that no string or
        // comment was read as running on to the end of the file.
        let mut numbers = lines_naming(&format!("{text}\nconnect"), named);
        assert!(
            numbers.pop().is_some_and(|last| last > lines.len()),
            "{shown} was not read to its end"
        );
        if shown == CLIENT_FILE {
            client_named = !lines_naming(&text, |word| word == CLIENT).is_empty();
            let visible = lines_naming(&text, |word| word == "pub");
            let visible: Vec<&str> = visible.iter().map(|at| lines[at - 1].trim()).collect();
            assert_eq!(visible, CLIENT_FILE_VISIBLE, "{CLIENT_FILE} hands out more");
        } else {
            numbers.extend(lines_naming(&text, |word| word == CLIENT));
        }
        for number in numbers {
            found.push(format!("{shown}:{number}: {}", lines[number - 1].trim()));
        }
    }
    assert!(
        found.is_empty(),
        "offhand sends nothing anywhere but to the model endpoint a person named (AGENTS.md, \
         Safety: \"No telemetry\"; README.md, Privacy), so its own code names no network API \
         outside {CLIENT_FILE}. These lines do: {found:#?}\n\
         A network path the plan calls for is listed in ALLOWED in \
         crates/core/tests/network_rules.rs with its reason, in the commit that adds it. \
         A name that only looks like one (a variable called `net`) gets another name."
    );
    // An exception for a file that is gone, or that asks nothing, is none
    // to keep.
    assert!(client_named, "{CLIENT_FILE} does not name `{CLIENT}`");
}

#[test]
fn the_http_client_is_a_name_of_its_one_file() {
    let named = r#"use ureq::Agent;
let answer = ureq::get(address).call()?;
let agent: ureq::Agent = config.into(); // ureq
"#;
    let client = |text: &str| lines_naming(text, |word| word == CLIENT);
    assert_eq!(client(named), [1, 2, 3]);
    let only_mentioned = r#"// The client is ureq.
let said = "ureq"; let request = required + ureq_like;
"#;
    assert_eq!(client(only_mentioned), [0_usize; 0]);
    let handed_out = "pub(super) use ureq as web;\npub(crate) fn web() {}\n// pub\n";
    assert_eq!(lines_naming(handed_out, |word| word == "pub"), [1, 2]);
    // The file that may name it is no file that may name a socket.
    assert!(!ALLOWED.contains(&CLIENT_FILE));
    assert!(is_network_name("TcpStream") && !is_network_name(CLIENT));
}

#[test]
fn a_network_name_counts_only_in_code() {
    let named = r##"use std::net::TcpStream;
use std::{fs, net};
let bound = std::net::UdpSocket::bind(at);
let made = unsafe { libc::socket(family, kind, 0) };
use windows::Win32::Networking::WinSock::WSAStartup;
use windows::Win32::System::Pipes::CreateNamedPipeW;
let page = "https://example.com"; let open = TcpStream::connect(at);
let quote = '"'; let listener = TcpListener::bind(at); let other = '"';
fn held<'a>(text: &'a str) -> &'a str { tokio::net::lookup_host(text) }
"##;
    assert_eq!(network_lines(named), [1, 2, 3, 4, 5, 6, 7, 8, 9]);

    let only_mentioned = r###"// A comment may say std::net and TcpStream.
/* So may a block comment: UdpSocket, /* nested: net */ and net again. */
let text = "std::net::TcpStream, \" and still net";
let raw = r#"a "net" in a raw string"#; let r#type = br"net";
let (quote, escaped, slash) = ('"', '\'', '\\'); // net
let network = internet + magnet;
/// Doc text: `ToSocketAddrs`.
fn planet<'net_like>() {}
"###;
    assert_eq!(network_lines(only_mentioned), [0_usize; 0]);
}

#[test]
fn x11rbs_own_ways_to_a_server_are_network_names() {
    let named = r#"let (conn, screen) = x11rb::connect(None)?;
let (conn, screen) = RustConnection::connect(Some("localhost:1"))?;
use x11rb::rust_connection::{DefaultStream, RustConnection};
let (conn, screen) = XCBConnection::connect(None)?;
use x11rb::xcb_ffi;
let parsed = parse_display::parse_display(Some("example.com:0"))?;
let parsed = parse_display_with_file_exists_callback(named, |_| false)?;
fn host(parsed: &ParsedDisplay) -> &str { &parsed.host }
for address in parsed.connect_instruction() {}
let tcp = ConnectAddress::Hostname("localhost", 6001);
"#;
    assert_eq!(network_lines(named), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

    let a_stream_offhand_opened = r#"use x11rb::connection::Connection;
let conn = RustConnection::connect_to_stream_with_auth_info(stream, screen, kind, key)?;
let desktop = Desktop::connect_to(Some(display), false, limit)?;
let connected = stream.connect_addr(&named)?; disconnect(reconnect);
"#;
    assert_eq!(network_lines(a_stream_offhand_opened), [0_usize; 0]);
}

#[test]
fn zbuss_own_ways_to_a_bus_are_network_names() {
    let named = r#"let transport = Transport::Tcp(tcp);
let bus = zbus::connection::Builder::ibus()?.build().await?;
let bus = Builder::tcp_stream(stream).build().await?;
fn held(messages: zbus::MessageStream) {}
let messages = builder.build_message_stream().await?;
"#;
    assert_eq!(network_lines(named), [1, 2, 3, 4, 5]);

    let messages_on_a_stream_offhand_opened = r#"use zbus::connection::handshake::Command;
let call = Message::method_call(path, member)?.destination(to)?.build(&body)?;
let door = bus_address::door(&address)?; let session = Bus::open(&door, limit)?;
"#;
    assert_eq!(
        network_lines(messages_on_a_stream_offhand_opened),
        [0_usize; 0]
    );
}
