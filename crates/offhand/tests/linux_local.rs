//! Runs the built binary with a `DISPLAY` that could send it to the
//! network, and listens for the connection it must never open. No test
//! here touches a display: the ones named have no X server.

#![cfg(target_os = "linux")]

use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::Duration;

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

/// What `offhand <command> --json` prints with `DISPLAY` set to `display`,
/// and the code it ends with.
fn offhand(command: &str, display: &str) -> (Option<i32>, Value) {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args([command, "--json", "--config"])
        .arg(config)
        .env("DISPLAY", display)
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs");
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
