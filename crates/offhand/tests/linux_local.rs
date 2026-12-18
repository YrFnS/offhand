//! Runs the built binary with a `DISPLAY` that could send it to the
//! network, and listens for the connection it must never open; and with
//! one whose server never answers. No test that runs by default touches a
//! display: the ones named have no X server. The one that is ignored names
//! an accessibility bus that could send the binary to the network, and
//! needs an X server for that.

#![cfg(target_os = "linux")]

use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};
use std::{env, fs, process};

use serde_json::Value;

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
        let found = (40_000..50_000_u16).rev().filter(free).find_map(|number| {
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

/// What `offhand <command> --json` prints with `DISPLAY` set to `display`
/// and the defaults for settings, and the code it ends with.
fn offhand(command: &str, display: &str) -> (Option<i32>, Value) {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    offhand_with(command, display, &config)
}

/// The same with the settings file `config`.
fn offhand_with(command: &str, display: &str, config: &Path) -> (Option<i32>, Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args([command, "--json", "--config"])
        .arg(config)
        .env("DISPLAY", display)
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::piped())
        .spawn()
        .expect("the offhand binary starts");
    // A command that waits with no end fails its test and does not hang it.
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().expect("a child to wait for").is_none() {
        if Instant::now() > deadline {
            child.kill().expect("the child is stopped");
            panic!("offhand {command} did not end with DISPLAY={display}");
        }
        sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().expect("the child's output");
    let printed = serde_json::from_slice(&output.stdout).expect("one JSON object");
    (output.status.code(), printed)
}

#[test]
fn no_display_name_makes_the_binary_open_a_tcp_connection() {
    let watch = TcpWatch::start();
    let number = watch.number;
    for command in ["windows", "apps", "displays", "observe"] {
        // No X server has a socket for this display, so nothing answers.
        for display in [format!(":{number}"), format!("unix:{number}.0")] {
            let (ended, printed) = offhand(command, &display);
            assert_eq!(ended, Some(1), "{command} {display}");
            assert_eq!(printed["error"]["code"], "io", "{command} {display}");
        }
        // A host is asked nothing, this computer under its network names too.
        for host in ["localhost", "127.0.0.1", "[::1]"] {
            let display = format!("{host}:{number}");
            let (ended, printed) = offhand(command, &display);
            assert_eq!(ended, Some(1), "{command} {display}");
            let error = &printed["error"];
            assert_eq!(error["code"], "unsupported", "{command} {display}");
            let message = error["message"].as_str().expect("a message");
            assert!(message.contains("offhand uses local displays only"));
            assert!(message.contains(&display), "{message}");
        }
    }

    for display in [format!(":{number}"), format!("localhost:{number}")] {
        let (ended, printed) = offhand("doctor", &display);
        assert_eq!(ended, Some(1), "doctor {display}");
        let platform = &printed["data"]["checks"][1];
        assert_eq!(platform["status"], "problem", "doctor {display}");
        let message = platform["message"].as_str().expect("a message");
        assert!(message.contains(&format!("DISPLAY={display}")), "{message}");
    }
    assert_eq!(watch.seen(), 0, "TCP connections were opened");
}

/// Needs a real X server, which `doctor` asks for a connection and for
/// where the accessibility bus is: run it under a private virtual one,
/// `xvfb-run -a cargo test -p offhand --test linux_local -- --ignored`.
/// It needs `xprop` (Debian: `x11-utils`). No bus is asked anything.
#[test]
#[ignore = "asks the X display, which must be a private one, where the accessibility bus is"]
fn no_bus_address_makes_the_binary_open_a_tcp_connection() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a listener");
    let port = listener.local_addr().expect("its address").port();
    listener.set_nonblocking(true).expect("a listener");
    // An address an accessibility bus left on the root window comes before
    // the session bus.
    let mut remove = Command::new("xprop");
    remove.args(["-root", "-remove", "AT_SPI_BUS"]);
    assert!(remove.status().expect("xprop runs").success());

    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let forms = [
        format!("tcp:host=127.0.0.1,port={port}"),
        format!("nonce-tcp:host=127.0.0.1,port={port},noncefile=/dev/null"),
        format!("tcp:host=localhost,port={port},family=ipv4;unixexec:path=/bin/true"),
    ];
    for variable in ["AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS"] {
        for form in &forms {
            let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
                .args(["doctor", "--json", "--config"])
                .arg(&config)
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("AT_SPI_BUS_ADDRESS")
                .env(variable, form)
                .output()
                .expect("the offhand binary runs");
            let printed: Value = serde_json::from_slice(&output.stdout).expect("one JSON object");
            let checks = &printed["data"]["checks"];
            let server = checks[1]["message"].as_str().expect("a message");
            assert!(server.contains("an X11 display answers"), "{server}");
            let said = checks[2]["message"].as_str().expect("a message");
            assert_eq!(checks[2]["status"], "problem", "{variable}={form}: {said}");
            assert!(said.contains("offhand uses local buses only"), "{said}");
            assert!(said.contains(form.as_str()), "{said}");
            // What to do names the variable that holds the address.
            let fix = checks[2]["fix"].as_str().expect("a fix");
            assert!(fix.contains(variable), "{variable}: {fix}");
        }
    }
    sleep(Duration::from_millis(50));
    let came = listener.accept();
    assert!(came.is_err(), "a TCP connection was opened: {came:?}");
}

#[test]
fn a_silent_x_server_ends_the_command_at_limits_request_millis() {
    // The abstract socket of a display that has no X server, so nothing is
    // written to the folder X servers use.
    let found = (30_000..40_000_u16).rev().find_map(|number| {
        let file = format!("/tmp/.X11-unix/X{number}");
        let name = SocketAddr::from_abstract_name(&file).ok()?;
        let listener = UnixListener::bind_addr(&name).ok()?;
        (!Path::new(&file).exists()).then_some((number, listener))
    });
    let (number, listener) = found.expect("a display that is not there");
    // It takes every connection and never says a word.
    spawn(move || {
        let mut held = Vec::new();
        for taken in listener.incoming() {
            held.push(taken);
        }
    });
    let config = env::temp_dir().join(format!("offhand-silent-{}.toml", process::id()));
    fs::write(&config, "[limits]\nrequest_millis = 300\n").expect("a settings file");

    let silent = "no answer within 300 ms (limits.request_millis)";
    for command in ["windows", "doctor"] {
        let began = Instant::now();
        let (ended, printed) = offhand_with(command, &format!(":{number}"), &config);
        let took = began.elapsed();
        assert_eq!(ended, Some(1), "{command}");
        let (code, said) = match command {
            "doctor" => (&Value::Null, &printed["data"]["checks"][1]["message"]),
            _ => (&printed["error"]["code"], &printed["error"]["message"]),
        };
        assert!(code.is_null() || code == "io", "{command}: {printed}");
        let said = said.as_str().expect("a message");
        assert!(said.contains(silent), "{command}: {said}");
        let limit = Duration::from_millis(300);
        assert!(took >= limit && took < limit * 20, "{command}: {took:?}");
    }
    fs::remove_file(&config).expect("the settings file is removed");
}
