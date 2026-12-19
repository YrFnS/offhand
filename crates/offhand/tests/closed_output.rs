//! Runs the built binary with nobody reading its standard output, as
//! `offhand help | head -1` leaves it. What a command cannot print is an
//! error with an exit code of its own, and no panic.

use std::io;
use std::path::Path;
use std::process::{Command, Output};

/// `offhand` with `args`, its standard output a pipe whose reading end is
/// closed before it starts.
fn unread(args: &[&str]) -> Output {
    let (reader, writer) = io::pipe().expect("a pipe");
    drop(reader);
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .stdout(writer)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the offhand binary runs")
}

#[test]
fn a_closed_output_is_an_error_and_no_panic() {
    let config = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/empty.toml")
        .display()
        .to_string();
    // Text, the JSON of a result, and the JSON of arguments that are
    // refused: that ends with 2 whether or not it was printed, and says
    // no more.
    let cases: [(&[&str], i32); 6] = [
        (&["help"], 1),
        (&["version"], 1),
        (&["skill"], 1),
        (&["mcp", "--print-config"], 1),
        (
            &["run", "--json", "--config", &config, "tidy the desktop"],
            1,
        ),
        (&["windows", "--json", "--no-such-option"], 2),
    ];
    for (args, code) in cases {
        let output = unread(args);
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(!said.contains("panicked"), "{args:?}: {said}");
        assert_eq!(output.status.code(), Some(code), "{args:?}: {said}");
        let told = said.contains("writing to standard output");
        assert_eq!(told, code == 1, "{args:?}: {said}");
    }
}
