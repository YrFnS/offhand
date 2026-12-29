//! A stand-in for `offhand` in tests and in trials of the window by hand. It
//! answers from files beside itself: `<command>.out` to standard output,
//! `<command>.err` to standard error and `<command>.code` as its exit code.
//! `<command>.then`, when there, is what the next call says to standard output.
//! While `<command>.hang` is there it does not end, and adds dots to it. It
//! adds each command line it gets to `calls.log`, and to `arguments.log` with
//! each argument apart.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

fn main() -> ExitCode {
    let own = std::env::current_exe().expect("a program has a path");
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = arguments.first().cloned().unwrap_or_default();
    let file = |kind: &str| own.with_file_name(format!("{command}.{kind}"));

    // In one write: `writeln!` hands over the line and its end apart, and
    // another call of this program can write between the two.
    let add = |log: &str, line: String| {
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(own.with_file_name(log))
            .expect("a log that can be written");
        log.write_all(line.as_bytes()).expect("a line in the log");
    };
    add("calls.log", format!("{}\n", arguments.join(" ")));
    // A task with spaces in it is one argument.
    add("arguments.log", format!("{arguments:?}\n"));

    while let Ok(mut hang) = OpenOptions::new().append(true).open(file("hang")) {
        write!(hang, ".").expect("a dot in the file");
        drop(hang);
        thread::sleep(Duration::from_millis(50));
    }
    let out = fs::read_to_string(file("out")).unwrap_or_default();
    // Fails when the next call says the same as this one.
    _ = fs::rename(file("then"), file("out"));
    print!("{out}");
    eprint!("{}", fs::read_to_string(file("err")).unwrap_or_default());
    let code = fs::read_to_string(file("code")).unwrap_or_default();
    ExitCode::from(code.trim().parse().unwrap_or(0))
}
