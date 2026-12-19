//! What a program that `launch` starts is given: a small script of the
//! test's own writes down what it was started with, and the test reads it.

use std::fs;
use std::path::Path;

use crate::open::launch;
use crate::open_tests::{Scratch, appears};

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
    launch(&scratch.app("Reporter").unwrap()).unwrap();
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
