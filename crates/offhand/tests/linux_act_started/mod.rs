//! The programs a test of `linux_act` starts on its display.

use std::process::{Child, Command, Stdio};

/// A program this test started, stopped when the test ends, however it
/// ends.
pub struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

pub fn start(program: &str, arguments: &[&str]) -> Started {
    let started = Command::new(program)
        .args(arguments)
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(started.unwrap_or_else(|error| panic!("{program} starts: {error}")))
}
