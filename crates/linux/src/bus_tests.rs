//! The tests that listen as a D-Bus bus, at a Unix socket in a folder of
//! their own, and on TCP for the connection no bus address may make
//! offhand open. None of them touches a bus or a display of the session.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};
use std::{env, fs, process};

use offhand_core::error::ErrorCode;
use serde::Serialize;
use zbus::message::{Message, PrimaryHeader};
use zbus::wire::DynamicType;

use crate::a11y_bus::{self, Accessibility, Named, NoBus};
use crate::bus::{Bus, DAEMON, read};
use crate::local::Door;

/// The longest these tests let a bus be waited for.
pub(crate) const LIMIT: Duration = Duration::from_millis(200);

/// What a bus says to one call. None: nothing, ever.
type Says = dyn Fn(&Message) -> Option<Message> + Send + Sync;

/// A bus of one test's own, at a socket in a folder that is removed when
/// the test ends. It takes every connection, does the handshake, names
/// each connection `:1.7` and answers each call with what the test says.
pub(crate) struct Fake {
    folder: PathBuf,
    /// Every call that came, as `to path member`, and for the read of a
    /// property `to path Get property`.
    calls: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    pub(crate) fn start(
        test: &str,
        says: impl Fn(&Message) -> Option<Message> + Send + Sync + 'static,
    ) -> Self {
        // Tests run at once, and one may start several buses.
        static STARTED: AtomicUsize = AtomicUsize::new(0);
        let nth = STARTED.fetch_add(1, Ordering::SeqCst);
        let folder = env::temp_dir().join(format!("offhand-bus-{}-{nth}-{test}", process::id()));
        fs::create_dir_all(&folder).expect("a folder in the temporary folder");
        let listener = UnixListener::bind(folder.join("bus")).expect("a socket in the folder");
        let calls = Arc::new(Mutex::new(Vec::new()));
        let (says, heard): (Arc<Says>, _) = (Arc::new(says), calls.clone());
        spawn(move || {
            for taken in listener.incoming().flatten() {
                let (says, heard) = (says.clone(), heard.clone());
                spawn(move || serve(taken, &*says, &heard));
            }
        });
        Self { folder, calls }
    }

    pub(crate) fn door(&self) -> Door {
        Door::File(self.folder.join("bus"))
    }

    pub(crate) fn address(&self) -> String {
        format!("unix:path={},guid=0123", self.folder.join("bus").display())
    }

    pub(crate) fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("the calls").clone()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.folder);
    }
}

/// One connection of the bus, until its other end closes.
fn serve(taken: UnixStream, says: &Says, heard: &Mutex<Vec<String>>) -> Option<()> {
    let mut from = BufReader::new(taken.try_clone().ok()?);
    let mut to = taken;
    let mut line = String::new();
    while !line.ends_with("BEGIN\r\n") {
        line.clear();
        from.read_line(&mut line).ok().filter(|&read| read > 0)?;
        if line.contains("AUTH") {
            to.write_all(b"DATA\r\n").ok()?;
        } else if line.starts_with("DATA") {
            to.write_all(b"OK 0123456789abcdef0123456789abcdef\r\n")
                .ok()?;
        }
    }
    loop {
        let mut bytes = vec![0; 16];
        from.read_exact(&mut bytes).ok()?;
        let (_, length) = PrimaryHeader::parse_with_len(&bytes).ok()?;
        bytes.resize(length, 0);
        from.read_exact(&mut bytes[16..]).ok()?;
        let call = Message::from_parts(bytes, &mut Vec::new()).ok()?;
        let header = call.header();
        let said = |part: Option<String>| part.unwrap_or_default();
        let mut words = vec![
            said(header.destination().map(ToString::to_string)),
            said(header.path().map(ToString::to_string)),
            said(header.member().map(ToString::to_string)),
        ];
        if let Ok((_, property)) = call.body().deserialize::<(String, String)>() {
            words.push(property);
        }
        heard.lock().ok()?.push(words.join(" "));
        let answer = if words[2] == "Hello" {
            back(&call, &":1.7")
        } else {
            says(&call)
        };
        if let Some(answer) = answer {
            to.write_all(answer.data().bytes()).ok()?;
        }
    }
}

/// The answer to `call` that holds `body`.
pub(crate) fn back<B: Serialize + DynamicType>(call: &Message, body: &B) -> Option<Message> {
    Message::method_return(&call.header()).build(body).ok()
}

/// The refusal of `call` under the error name `name`.
pub(crate) fn refuse(call: &Message, name: &str) -> Option<Message> {
    let error = Message::error(&call.header(), name);
    error.build(&"refused").ok()
}

/// What `call` asks for: the name of its method.
pub(crate) fn member(call: &Message) -> String {
    let header = call.header();
    header.member().map(ToString::to_string).unwrap_or_default()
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
    let waited = told.recv_timeout(LIMIT * 50);
    waited.expect("the wait for a silent bus ends")
}

/// A bus that echoes the text of `Echo`, refuses `Refuse` and never
/// answers anything else.
fn echo(test: &str) -> Fake {
    Fake::start(test, |call| match member(call).as_str() {
        "Echo" => back(call, &call.body().deserialize::<String>().ok()?),
        "Refuse" => refuse(call, "org.example.No"),
        _ => None,
    })
}

#[test]
fn calls_sent_at_once_are_answered_each_in_its_place() {
    let fake = echo("order");
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    // More than go out at once, with a refusal among them.
    let mut calls = Vec::new();
    for number in 0..250 {
        let member = if number == 7 { "Refuse" } else { "Echo" };
        let text = number.to_string();
        calls.push(bus.method(DAEMON, "/a", "org.example.I", member, &text));
    }
    let calls: Vec<Message> = calls.into_iter().map(Result::unwrap).collect();
    let answers = bus.answers(&calls).expect("every call is answered");
    assert_eq!(answers.len(), 250);
    for (number, answer) in answers.iter().enumerate() {
        if number == 7 {
            let refusal = answer.as_ref().expect_err("a refusal");
            assert_eq!(refusal.name, "org.example.No");
            assert_eq!(refusal.words, "refused");
            assert_eq!(read::<String>(answer), None);
        } else {
            assert_eq!(read::<String>(answer), Some(number.to_string()));
            assert_eq!(read::<u32>(answer), None, "a text is no number");
        }
    }
    let hello = format!("{DAEMON} /org/freedesktop/DBus Hello");
    assert_eq!(fake.calls()[0], hello);
    assert_eq!(bus.answers(&[]).expect("nothing to wait for").len(), 0);
}

#[test]
fn a_name_d_bus_does_not_allow_is_an_error_and_not_a_panic() {
    let fake = echo("names");
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    for (to, path, member) in [
        ("", "/a", "Echo"),
        (DAEMON, "no path", "Echo"),
        (DAEMON, "/a", ""),
    ] {
        let built = bus.method(to, path, "org.example.I", member, &());
        assert_eq!(built.expect_err("no such name").code, ErrorCode::Io);
    }
}

#[test]
fn a_bus_that_stops_answering_ends_the_call_at_the_limit() {
    let fake = echo("silent");
    let door = fake.door();
    let (failed, took) = ended(move || {
        let mut bus = Bus::open(&door, LIMIT).expect("the bus takes the connection");
        let calls = ["Echo", "Sleep", "Echo"].map(|member| {
            let call = bus.method(DAEMON, "/a", "org.example.I", member, &"text");
            call.expect("a call")
        });
        bus.answers(&calls).expect_err("one call is never answered")
    });
    assert_eq!(failed.code, ErrorCode::Io);
    let silent = "no answer within 200 ms (limits.request_millis)";
    assert!(failed.message.contains(silent), "{}", failed.message);
    assert!(took >= LIMIT && took < LIMIT * 10, "{took:?}");
}

#[test]
fn a_bus_silent_from_the_first_line_is_given_up_on_at_the_limit() {
    let folder = env::temp_dir().join(format!("offhand-bus-{}-mute", process::id()));
    fs::create_dir_all(&folder).expect("a folder in the temporary folder");
    let listener = UnixListener::bind(folder.join("bus")).expect("a socket in the folder");
    let door = Door::File(folder.join("bus"));
    let (failed, took) = ended(move || {
        let failed = Bus::open(&door, LIMIT).err();
        // Held until here, so that the connection is taken and kept.
        drop(listener);
        failed.expect("a bus that says nothing is no bus")
    });
    _ = fs::remove_dir_all(&folder);
    assert_eq!(failed.code, ErrorCode::Io);
    assert!(took >= LIMIT && took < LIMIT * 10, "{took:?}");

    let nowhere = Door::File(folder.join("bus"));
    let failed = Bus::open(&nowhere, LIMIT).err();
    let failed = failed.expect("no socket is there");
    assert_eq!(failed.code, ErrorCode::Io);
}

#[test]
fn no_bus_address_opens_a_tcp_connection() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
    let port = listener.local_addr().expect("its address").port();
    listener.set_nonblocking(true).expect("a listener");
    let seen = Arc::new(AtomicUsize::new(0));
    let counted = seen.clone();
    spawn(move || {
        loop {
            match listener.accept() {
                Ok(_) => _ = counted.fetch_add(1, Ordering::SeqCst),
                Err(_) => sleep(Duration::from_millis(5)),
            }
        }
    });

    let not_local = [
        format!("tcp:host=127.0.0.1,port={port}"),
        format!("tcp:host=localhost,port={port},family=ipv4"),
        format!("nonce-tcp:host=127.0.0.1,port={port},noncefile=/dev/null"),
        format!("tcp:host=127.0.0.1,port={port};tcp:host=localhost,port={port}"),
        "unixexec:path=/bin/true".to_owned(),
        "autolaunch:".to_owned(),
    ];
    for address in &not_local {
        // The session bus hands out the same address when it is asked.
        let told = address.clone();
        let session = Fake::start("tcp", move |call| back(call, &told));
        let named = |variable: Option<&str>, property: Option<&str>, session: &str| Named {
            variable: variable.map(str::to_owned),
            property: property.map(str::to_owned),
            session: Some(session.to_owned()),
            runtime: None,
        };
        let sources = [
            named(Some(address), None, "unix:path=/nowhere"),
            named(None, Some(address), "unix:path=/nowhere"),
            named(None, None, address),
            named(None, None, &session.address()),
        ];
        for source in sources {
            let Err(NoBus::Failed(refused)) = a11y_bus::open(&source, LIMIT) else {
                panic!("{address} is taken, from {source:?}");
            };
            assert_eq!(refused.code, ErrorCode::Unsupported, "{address}");
            let said = &refused.message;
            assert!(said.contains("offhand uses local buses only"), "{said}");
            assert!(said.contains(address.as_str()), "{said}");
            let found = a11y_bus::probe(&source, LIMIT);
            assert!(matches!(found, Accessibility::Silent(_)), "{found:?}");
        }
    }
    // A Unix socket named before a TCP port is the one that is tried, and
    // the port is not turned to when the socket is not there.
    let first = format!("unix:path=/nowhere/offhand;tcp:host=127.0.0.1,port={port}");
    let source = Named {
        variable: Some(first),
        ..Named::default()
    };
    let Err(NoBus::Failed(failed)) = a11y_bus::open(&source, LIMIT) else {
        panic!("a socket that is not there is taken");
    };
    assert_eq!(failed.code, ErrorCode::Io);

    sleep(Duration::from_millis(50));
    let opened = seen.load(Ordering::SeqCst);
    assert_eq!(opened, 0, "TCP connections were opened");
}

/// `zbus` is built as its words only. What would open a connection for it
/// (its features `comms` and `default-rt`, with the crates `zocket` and
/// `zruntime`) is not in the build, so no call can reach it.
#[test]
fn zbus_is_built_without_its_own_way_to_a_bus() {
    let manifest = include_str!("../../../Cargo.toml");
    let wanted = r#"zbus = { version = "6.7.0", default-features = false, features = ["core"] }"#;
    assert!(manifest.contains(wanted), "the zbus line changed");
    let lock = include_str!("../../../Cargo.lock");
    for built in ["zocket", "zruntime", "async-io", "socket2", "tokio"] {
        assert!(!lock.contains(&format!("name = \"{built}\"")), "{built}");
    }
}
