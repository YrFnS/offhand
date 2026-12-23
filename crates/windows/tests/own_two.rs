//! Two platforms in one process, each on a thread of its own, as a server
//! on both desktops has them. Ignored by default; run each by hand and alone
//! with
//! `cargo test -p offhand-windows --test own_two -- --ignored --exact --nocapture <name>`:
//! what they look at happens once in a process, at its first start of UI
//! Automation.
//!
//! No app is started, nothing is posted and no window is read.

#![cfg(windows)]

use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use offhand_core::error::Error;
use offhand_windows::WindowsPlatform;

const TIMEOUT: Duration = Duration::from_secs(3);

type Make = fn(Duration) -> Result<WindowsPlatform, Error>;

/// Why each could not be made, when it could not.
fn made(first: Make, then: Make, at_once: bool) -> [Option<Error>; 2] {
    let (ready, both) = (&Barrier::new(2), &Barrier::new(2));
    thread::scope(|scope| {
        let one = scope.spawn(move || {
            let platform = if at_once {
                ready.wait();
                first(TIMEOUT)
            } else {
                let platform = first(TIMEOUT);
                ready.wait();
                platform
            };
            // Neither is dropped before the other is made.
            both.wait();
            platform.err()
        });
        let other = scope.spawn(move || {
            ready.wait();
            let platform = then(TIMEOUT);
            both.wait();
            platform.err()
        });
        [one, other].map(|thread| thread.join().expect("neither thread panics"))
    })
}

#[test]
#[ignore = "makes a desktop of its own"]
fn at_once() {
    let made = made(WindowsPlatform::new, WindowsPlatform::on_own_desktop, true);
    assert_eq!(made, [None, None]);
}

#[test]
#[ignore = "makes a desktop of its own"]
fn the_persons_first() {
    let made = made(WindowsPlatform::new, WindowsPlatform::on_own_desktop, false);
    assert_eq!(made, [None, None]);
}

#[test]
#[ignore = "makes a desktop of its own"]
fn the_agents_own_first() {
    let made = made(WindowsPlatform::on_own_desktop, WindowsPlatform::new, false);
    assert_eq!(made, [None, None]);
}
