//! What a program that `launch` starts is given: a small script of the
//! test's own writes down what it was started with, and the test reads it.
//! And what a line says of a program that ends at once, or of one whose
//! files answer only after the limit.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::OpenTarget;

use crate::open::{in_time, launch, open_in};
use crate::open_tests::{Scratch, appears, launched};

/// Writes into the folder it is given what the program was started with:
/// its open files as links in `fd`, the `stat` of one of its processes,
/// and last its process id in `pid`. `cp` is started by it and so holds
/// the same open files, beside the one with which it reads the folder.
const REPORT: &str = "/usr/bin/cp -rP /proc/self/fd \"$1/fd\"\n\
                      /usr/bin/cp /proc/self/stat \"$1/stat\"\n\
                      echo $$ > \"$1/pid.part\"\n\
                      /usr/bin/mv \"$1/pid.part\" \"$1/pid\"\n";

/// The process group in the text of a `/proc/<pid>/stat`: the third field
/// after the name, which stands in brackets.
fn group(stat: &str) -> u32 {
    let after_name = stat.rsplit_once(')').unwrap().1;
    after_name
        .split_whitespace()
        .nth(2)
        .unwrap()
        .parse()
        .unwrap()
}

/// What the open file `number` of this test leads to, when it is one that
/// a program the test starts is given too: one without close-on-exec,
/// which this test did not open and whatever started it handed down.
fn handed_down(number: &str) -> Option<String> {
    let info = fs::read_to_string(format!("/proc/self/fdinfo/{number}")).ok()?;
    let flags = info.lines().find_map(|line| line.strip_prefix("flags:"))?;
    let close_on_exec = u32::from_str_radix(flags.trim(), 8).ok()? & 0o2_000_000 != 0;
    let target = fs::read_link(format!("/proc/self/fd/{number}")).ok()?;
    (!close_on_exec).then(|| target.to_str().unwrap().to_owned())
}

#[test]
fn a_launched_program_has_no_input_or_output_and_a_group_of_its_own() {
    let scratch = Scratch::new("given");
    let (script, report) = (scratch.at("report.sh"), scratch.at("report"));
    fs::write(&script, REPORT).unwrap();
    fs::create_dir_all(&report).unwrap();
    // A file this test holds open while the program starts.
    let held = fs::File::create(scratch.at("held")).unwrap();
    // `sh` reads the script as its program. Run as a file of its own, one
    // just written can fail to start while another test starts a program.
    let exec = format!("Name=Reporter\nExec=/bin/sh {script} {report}");
    scratch.entry("reporter.desktop", &exec);
    launch(&scratch.app("Reporter").unwrap(), &[]).unwrap();
    let report = Path::new(&report);
    assert!(appears(&report.join("pid")), "the script did not end");
    drop(held);

    // shortcut: where the test's own input is `/dev/null`, as some
    // runners give it, the first of these three pins nothing.
    let mut open_files = Vec::new();
    for file in fs::read_dir(report.join("fd")).unwrap() {
        let file = file.unwrap();
        let name = file.file_name().into_string().unwrap();
        let target = fs::read_link(file.path()).unwrap();
        open_files.push((name, target.to_str().unwrap().to_owned()));
    }
    for at in ["0", "1", "2"] {
        let target = open_files.iter().find(|(name, _)| name == at);
        assert_eq!(target.map(|(_, to)| to.as_str()), Some("/dev/null"));
    }
    // Any other is `cp`'s own, on the folder in `/proc` that it copies, or
    // one this test was itself handed down: no file the test opened, as
    // `held`, reaches the program.
    for (name, target) in &open_files {
        let own = target.starts_with("/proc/");
        let passed = handed_down(name).as_ref() == Some(target);
        assert!(
            ["0", "1", "2"].contains(&name.as_str()) || own || passed,
            "{name}: {target}"
        );
    }

    let pid: u32 = fs::read_to_string(report.join("pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let theirs = group(&fs::read_to_string(report.join("stat")).unwrap());
    let ours = group(&fs::read_to_string("/proc/self/stat").unwrap());
    assert_eq!(theirs, pid, "the program leads a group of its own");
    assert_ne!(theirs, ours);
}

impl Scratch {
    /// Opens the app `name` as an `open` line does.
    fn open(&self, name: &str, timeout: Duration) -> Result<(), Error> {
        let target = OpenTarget::App(name.to_owned());
        open_in(self.places.clone(), &target, 3, timeout)
    }

    /// Lists an app `name` that runs `script`.
    fn script(&self, name: &str, script: &str) {
        let file = self.at(&format!("{name}.sh"));
        fs::write(&file, script).unwrap();
        let exec = format!("Name={name}\nExec=/bin/sh {file}");
        self.entry(&format!("{name}.desktop"), &exec);
    }
}

#[test]
fn a_program_that_fails_at_once_fails_the_line() {
    let scratch = Scratch::new("fails");
    scratch.entry("false.desktop", "Name=False\nExec=/usr/bin/false");
    scratch.script("Killed", "kill -9 $$\n");
    for (name, how) in [("False", "exit status: 1"), ("Killed", "signal: 9")] {
        let failed = scratch.open(name, Duration::from_secs(5)).unwrap_err();
        assert_eq!(failed.code, ErrorCode::Io, "{name}");
        assert!(failed.message.contains(how), "{}", failed.message);
    }
}

#[test]
fn a_program_that_hands_over_or_stays_is_opened() {
    let scratch = Scratch::new("stays");
    // As one does that hands what it was given to the copy that runs.
    scratch.entry("over.desktop", "Name=Over\nExec=/usr/bin/true");
    assert_eq!(scratch.open("Over", Duration::from_secs(5)), Ok(()));
    // The line does not wait to see how one ends that stays.
    scratch.script("Stays", "sleep 3\nexit 1\n");
    let start = Instant::now();
    assert_eq!(scratch.open("Stays", Duration::from_secs(20)), Ok(()));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn nothing_is_started_once_the_wait_is_over() {
    let scratch = Scratch::new("late");
    let made = scratch.at("made");
    let entry = scratch.root.join("data/applications/late.desktop");
    let fifo = Command::new("/usr/bin/mkfifo").arg(&entry).status();
    assert!(fifo.unwrap().success());
    let failed = scratch.open("Late", Duration::from_millis(300));
    let message = failed.unwrap_err().message;
    // The file answers now, and names a program that can be started.
    let text =
        format!("[Desktop Entry]\nType=Application\nName=Late\nExec=/usr/bin/touch {made}\n");
    fs::write(&entry, text).unwrap();
    thread::sleep(Duration::from_secs(1));
    assert!(!Path::new(&made).exists(), "started after: {message}");
    assert!(message.contains("started nothing"), "{message}");
}

#[test]
fn a_start_that_was_begun_in_time_is_told_as_it_went() {
    let start = |takes: u64| {
        let slow = move |_: &_| {
            thread::sleep(Duration::from_millis(takes));
            Ok(7)
        };
        let found = || Ok(launched("/nowhere/offhand-app", &[]));
        in_time(Duration::from_millis(200), found, slow)
    };
    assert_eq!(start(300), Ok(7));
    // One that never comes back is not waited for without end.
    let failed = start(3000).unwrap_err();
    assert_eq!(failed.code, ErrorCode::Io);
    assert!(
        failed.message.contains("may still open"),
        "{}",
        failed.message
    );
}
