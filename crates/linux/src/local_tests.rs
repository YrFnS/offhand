//! The tests that listen: for the TCP connection offhand must never open,
//! and as an X server's socket in a folder of their own. None of them
//! touches a display.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{SocketAddr, UnixListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};
use std::{env, fs, process};

use offhand_core::error::{Error, ErrorCode};
use x11rb::rust_connection::{PollMode, Stream};

use crate::acting_tests::{setup, slow};
use crate::display_name::Named;
use crate::local::Local;
use crate::x11::{Desktop, NoDisplay};

/// The longest these tests let a server be waited for.
pub(crate) const LIMIT: Duration = Duration::from_millis(200);

/// Display 7, the one the tests' own sockets stand for.
const SEVEN: Named = Named {
    number: 7,
    screen: 0,
};

/// A folder of one test's own, for the socket it listens at, removed when
/// the test ends.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new(test: &str) -> Self {
        let folder = env::temp_dir().join(format!("offhand-linux-{}-{test}", process::id()));
        fs::create_dir_all(&folder).expect("a folder in the temporary folder");
        Self(folder)
    }

    /// The file an X server of display 7 would listen at, were this folder
    /// the one X servers use.
    pub(crate) fn door(&self) -> PathBuf {
        self.0.join("X7")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// Listeners on this computer's own addresses, at the TCP port an X server
/// of the display `number` would be reached at, which take every
/// connection and count it.
struct TcpWatch {
    number: u16,
    seen: Arc<AtomicUsize>,
    over: Arc<AtomicBool>,
    takers: Vec<JoinHandle<()>>,
}

impl TcpWatch {
    /// Watches the port of a display that has no socket file and whose
    /// port is free.
    fn start() -> Self {
        let free = |number: &u16| !Path::new(&format!("/tmp/.X11-unix/X{number}")).exists();
        let found = (50_000..=59_535_u16).rev().filter(free).find_map(|number| {
            let port = 6000 + number;
            let own = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok()?;
            // A computer without IPv6 has no such address to listen on.
            let other = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).ok();
            Some((number, [Some(own), other]))
        });
        let (number, listeners) = found.expect("a free port for a display that is not there");
        let (seen, over) = (
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let takers = listeners.into_iter().flatten().map(|listener| {
            let (seen, over) = (seen.clone(), over.clone());
            listener.set_nonblocking(true).expect("a listener");
            spawn(move || {
                while !over.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok(_) => _ = seen.fetch_add(1, Ordering::SeqCst),
                        Err(_) => sleep(Duration::from_millis(5)),
                    }
                }
            })
        });
        let takers = takers.collect();
        Self {
            number,
            seen,
            over,
            takers,
        }
    }

    /// How many TCP connections came, once the watch has had time to take
    /// one that was just opened.
    fn seen(self) -> usize {
        sleep(Duration::from_millis(50));
        self.over.store(true, Ordering::SeqCst);
        for taker in self.takers {
            taker.join().expect("a taker that ends");
        }
        self.seen.load(Ordering::SeqCst)
    }
}

fn absent(display: &str) -> NoDisplay {
    match Desktop::connect_to(Some(display), false, LIMIT) {
        Ok(_) => panic!("an X server answers at {display}"),
        Err(absent) => absent,
    }
}

#[test]
fn no_display_name_opens_a_tcp_connection() {
    let watch = TcpWatch::start();
    let number = watch.number;
    // No X server has a socket for this display, so nothing answers.
    for display in [format!(":{number}"), format!("unix:{number}")] {
        let absent = absent(&display);
        assert!(matches!(absent, NoDisplay::Refused { .. }), "{absent:?}");
    }
    // A host is asked nothing, this computer under its network names too.
    for host in ["localhost", "127.0.0.1", "[::1]", "tcp/localhost"] {
        let display = format!("{host}:{number}");
        assert_eq!(absent(&display), NoDisplay::NotLocal { display });
    }
    assert_eq!(watch.seen(), 0, "TCP connections were opened");
}

/// `local.rs` is let off the rule that no file names a network API
/// (`crates/core/tests/network_rules.rs`), so this holds it to the names
/// that cannot leave the computer.
#[test]
fn the_file_that_opens_the_socket_names_no_way_to_another_computer() {
    let source = include_str!("local.rs");
    for name in [
        "Tcp",
        "Udp",
        "IpAddr",
        "Ipv4",
        "Ipv6",
        "ToSocketAddrs",
        "std::net",
    ] {
        assert!(!source.contains(name), "local.rs names {name}");
    }
    assert!(source.contains("std::os::unix::net::{SocketAddr, UnixStream}"));
}

#[test]
fn the_stream_hands_out_what_the_server_sent_and_read_never_waits() {
    let folder = Folder::new("stream");
    let listener = UnixListener::bind(folder.door()).expect("a socket in the folder");
    let local = Local::open(&folder.door(), LIMIT).expect("the socket takes a connection");
    let (mut server, _) = listener.accept().expect("the connection");
    let (mut read, mut none) = ([0; 3], Vec::new());
    let kind = |read: std::io::Result<usize>| read.map_err(|error| error.kind());

    assert_eq!(
        kind(local.read(&mut read, &mut none)),
        Err(ErrorKind::WouldBlock)
    );
    server.write_all(b"hello").unwrap();
    local.poll(PollMode::Readable).unwrap();
    assert_eq!(kind(local.read(&mut read, &mut none)), Ok(3));
    assert_eq!(&read, b"hel");
    // What is left needs no second wait.
    local.poll(PollMode::Readable).unwrap();
    assert_eq!(kind(local.read(&mut read, &mut none)), Ok(2));
    assert_eq!(&read[..2], b"lo");
    assert_eq!(
        kind(local.read(&mut read, &mut none)),
        Err(ErrorKind::WouldBlock)
    );

    local.poll(PollMode::ReadAndWritable).unwrap();
    assert_eq!(kind(local.write(b"ping", &mut none)), Ok(4));
    let mut sent = [0; 4];
    server.read_exact(&mut sent).unwrap();
    assert_eq!(&sent, b"ping");

    // A server that closed reads as the end, and is not waited for.
    drop(server);
    local.poll(PollMode::Readable).unwrap();
    assert_eq!(kind(local.read(&mut read, &mut none)), Ok(0));
    local.poll(PollMode::Readable).unwrap();
}

#[test]
fn with_no_socket_file_the_abstract_socket_of_the_same_name_is_opened() {
    let folder = Folder::new("abstract");
    let door = folder.door();
    let missing = Local::open(&door, LIMIT).map(drop);
    assert_eq!(
        missing.map_err(|error| error.kind()),
        Err(ErrorKind::NotFound)
    );

    let name = SocketAddr::from_abstract_name(door.as_os_str().as_bytes()).unwrap();
    let listener = UnixListener::bind_addr(&name).expect("an abstract socket");
    assert!(!door.exists());
    Local::open(&door, LIMIT).expect("the abstract socket takes a connection");
    listener.accept().expect("the connection");
}

#[test]
fn a_server_that_closes_before_it_answers_is_refused() {
    let folder = Folder::new("closes");
    let listener = UnixListener::bind(folder.door()).expect("a socket in the folder");
    let closing = spawn(move || drop(listener.accept()));
    let Err(absent) = Desktop::connect_at(&folder.door(), SEVEN, ":7", LIMIT) else {
        panic!("a server that says nothing is no X server");
    };
    closing.join().unwrap();
    let NoDisplay::Refused { display, error } = absent else {
        panic!("{absent:?}");
    };
    assert_eq!(display, ":7");
    assert!(!error.is_empty());
}

/// A server at `door` that takes one connection and never says a word, for
/// as long as what this gives back is kept.
fn silent(door: &Path) -> Sender<()> {
    let listener = UnixListener::bind(door).expect("a socket in the folder");
    let (keep, kept) = channel::<()>();
    spawn(move || {
        let held = listener.accept();
        _ = kept.recv();
        drop(held);
    });
    keep
}

/// The display 7 of the X server at `door`.
pub(crate) fn seven(door: &Path) -> Desktop {
    let opened = Desktop::connect_at(door, SEVEN, ":7", LIMIT);
    opened.unwrap_or_else(|absent| panic!("the stand-in takes a connection: {absent:?}"))
}

#[test]
fn an_answer_that_comes_a_byte_at_a_time_ends_at_the_limit_of_one_wait() {
    let folder = Folder::new("drips");
    slow(&folder.door(), LIMIT / 10, true);
    let desktop = seven(&folder.door());
    let (read, took) = ended(move || desktop.property(desktop.root, 1, 1).map(drop));
    let failed = read.expect_err("48 bytes need almost five times the limit");
    assert_eq!(failed.code, ErrorCode::Io);
    let said = "no answer within 200 ms (limits.request_millis)";
    assert!(failed.message.contains(said), "{}", failed.message);
    assert!(took >= LIMIT && took < LIMIT * 3, "{took:?}");
}

#[test]
fn many_answers_that_each_come_late_end_at_the_limit_of_them_all() {
    let folder = Folder::new("late");
    slow(&folder.door(), LIMIT / 3, false);
    let desktop = seven(&folder.door());
    let (read, took) = ended(move || {
        let _within = desktop.within(LIMIT * 2);
        let reads = (0..50).map(|_| desktop.property(desktop.root, 1, 1));
        reads.collect::<Result<Vec<_>, _>>().map(drop)
    });
    let failed = read.expect_err("fifty answers need far longer");
    let said = "not all of them within 400 ms";
    assert!(failed.message.contains(said), "{}", failed.message);
    assert!(took >= LIMIT * 2 && took < LIMIT * 4, "{took:?}");
}

#[test]
fn a_reply_that_claims_gigabytes_is_refused_by_its_head() {
    let folder = Folder::new("huge");
    let listener = UnixListener::bind(folder.door()).expect("a socket in the folder");
    let local = Local::open(&folder.door(), LIMIT).expect("the socket takes a connection");
    let (mut server, _) = listener.accept().expect("the connection");
    server.write_all(&setup()).unwrap();
    local.poll(PollMode::Readable).unwrap();
    let mut read = [0; 4096];
    let count = local.read(&mut read, &mut Vec::new()).expect("the setup");
    assert_eq!(count, setup().len());
    let mut head = [0; 32];
    head[0] = 1;
    head[4..8].fill(0xff);
    server.write_all(&head).unwrap();
    let refused = local.poll(PollMode::Readable).expect_err("16 GiB");
    assert_eq!(refused.kind(), ErrorKind::InvalidData);
    assert!(refused.to_string().contains("17179869212 bytes"));
    // x11rb is never handed the head that it would set memory aside by.
    let handed = local.read(&mut read, &mut Vec::new());
    assert_eq!(
        handed.map_err(|error| error.kind()),
        Err(ErrorKind::WouldBlock)
    );
}

#[test]
fn a_server_whose_queue_is_full_is_not_waited_for_longer_than_the_limit() {
    let folder = Folder::new("full");
    let _listener = UnixListener::bind(folder.door()).expect("a socket in the folder");
    let door = folder.door();
    let (refused, took) = ended(move || {
        // Nobody accepts: the queue takes some, and the next one waits.
        let opened = (0..5000).map(|_| Local::open(&door, LIMIT));
        let mut held = Vec::new();
        for opened in opened {
            match opened {
                Ok(local) => held.push(local),
                Err(error) => return Some(error.kind()),
            }
        }
        None
    });
    assert_eq!(refused, Some(ErrorKind::TimedOut));
    assert!(took < LIMIT * 20, "{took:?}");
}

/// What `work` gives and how long it took. It runs on a thread of its own,
/// so that a wait with no end fails the test and does not hang it.
pub(crate) fn ended<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> (T, Duration) {
    let (tell, told) = channel();
    spawn(move || {
        let began = Instant::now();
        let done = work();
        _ = tell.send((done, began.elapsed()));
    });
    told.recv_timeout(LIMIT * 50)
        .expect("the wait for a silent X server ends")
}

#[test]
fn a_server_that_never_answers_is_given_up_on_at_the_limit() {
    let folder = Folder::new("silent");
    let door = folder.door();
    let _server = silent(&door);
    let (absent, took) = ended(move || Desktop::connect_at(&door, SEVEN, ":7", LIMIT).err());
    let absent = absent.expect("a server that says nothing is no X server");
    let NoDisplay::Refused { error, .. } = &absent else {
        panic!("{absent:?}");
    };
    assert_eq!(error, "no answer within 200 ms (limits.request_millis)");
    assert!(took >= LIMIT && took < LIMIT * 10, "{took:?}");
    assert_eq!(Error::from(absent).code, ErrorCode::Io);
}

#[test]
fn every_wait_of_the_stream_ends_at_the_limit() {
    let folder = Folder::new("waits");
    let door = folder.door();
    let _server = silent(&door);
    let (kinds, took) = ended(move || {
        let local = Local::open(&door, LIMIT).expect("the socket takes a connection");
        let answer = local.poll(PollMode::Readable);
        // A server that reads nothing leaves no room after a while.
        let mut writes = (0..10_000).map(|_| local.write(&[0; 65_536], &mut Vec::new()));
        let full = writes.find_map(Result::err);
        (
            answer.map_err(|error| error.kind()),
            full.map(|error| error.kind()),
        )
    });
    assert_eq!(kinds, (Err(ErrorKind::TimedOut), Some(ErrorKind::TimedOut)));
    assert!(took >= LIMIT * 2 && took < LIMIT * 20, "{took:?}");
}
