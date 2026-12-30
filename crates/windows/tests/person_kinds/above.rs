//! A window of a program run as administrator, with offhand not: `observe`
//! and a drive batch of one typed letter. Part of `person_kinds`.
//!
//! The test must run as administrator itself, as on GitHub's runner; where
//! it does not, it says so and starts nothing. It starts Character Map,
//! brings it to the front with `window front` (see `common/front.rs`), gives
//! its field the keyboard and starts a second copy of this test program at
//! medium integrity (`below.rs`), which is the offhand that is asked and
//! writes what it was answered to a file. Then the test reads, as
//! administrator, whether the letter is in the field: what the call that
//! posts input gives back says nothing of that (agent-desktop, commit
//! 433a9ca, `probes/windows/FINDINGS.md`, row A9-3).

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Config, Drive, Limits};
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role};
use offhand_core::platform::{ElementAction, Platform, WindowHandle};
use offhand_core::session::Session;
use offhand_windows::{WindowsPlatform, elevated};

use crate::below::{self, Below};
use crate::common::front::brought_forward;
use crate::common::{FIELD, all, desktop, find, read, start};

/// Set for the second copy of this test program: the window it is asked
/// about, and after a bar the file it writes its lines to.
const BELOW: &str = "OFFHAND_TEST_BELOW_THE_WINDOW";
/// The test that the copy runs.
const BELOW_HALF: &str = "above::the_part_below_reads_and_types_into_the_window_above";
/// What that copy types.
const LETTER: &str = "q";

/// Appends `line` to the file at `to`, and prints it.
fn tell(to: &Path, line: &str) {
    println!("{line}");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(to);
    _ = file.and_then(|mut file| writeln!(file, "{line}"));
}

#[test]
#[ignore = "the half of the test below that runs at medium integrity; alone it does nothing"]
fn the_part_below_reads_and_types_into_the_window_above() {
    let Ok(asked) = std::env::var(BELOW) else {
        return;
    };
    let (window, to) = asked.split_once('|').expect("a window and a file");
    let window = WindowHandle(window.parse().expect("the handle of a window"));
    let to = Path::new(to);
    let level = below::integrity();
    tell(
        to,
        &format!(
            "RAN: the part below runs at integrity level {level:x?}, where medium is {:x} and \
             high {:x}; `elevated` says {:?} of it",
            below::MEDIUM,
            below::HIGH,
            elevated()
        ),
    );
    if level != Some(below::MEDIUM) {
        tell(
            to,
            "NOT VERIFIED: that is not medium, so nothing was asked of the window above",
        );
        return;
    }
    let mut platform = match WindowsPlatform::new(Duration::from_secs(5)) {
        Ok(platform) => platform,
        Err(error) => {
            tell(
                to,
                &format!("NOT VERIFIED: UI Automation did not start below: {error}"),
            );
            return;
        }
    };
    let listed = platform.windows().map(|windows| {
        let found = windows.into_iter().find(|listed| listed.handle == window);
        found.map(|window| window.app)
    });
    tell(
        to,
        &format!(
            "MEASURED: from below the window above is listed as a window of the app {listed:?}"
        ),
    );

    let rules = Config::default().risk_rules();
    let rules = rules.expect("the default rules are valid");
    let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
    let mut session = session.with_person(&Drive::default()).with_questions(0);
    session.bind(window).expect("the session had none");
    let number = match session.observe(&mut platform) {
        Ok((number, snapshot)) => {
            let elements = snapshot.elements();
            let field = |one: &Element| one.role == Role::TextField && one.name == FIELD;
            let line = format!(
                "MEASURED: from below `observe` of the window above read {} elements; its text \
                 field is among them: {}",
                elements.len(),
                elements.iter().any(field)
            );
            tell(to, &line);
            number
        }
        Err(error) => {
            let code = error.code.as_str();
            tell(
                to,
                &format!(
                    "MEASURED: from below `observe` of the window above ended with {code}: {error}"
                ),
            );
            0
        }
    };
    let line = format!("type \"{LETTER}\"");
    let batch = parse_batch(&line, 10).expect("the line parses");
    let went = match session.run(&mut platform, number, &batch) {
        Ok(ran) => ran.stopped.map_or_else(
            || "ran".to_owned(),
            |stop| format!("stopped with {}: {}", stop.error.code.as_str(), stop.error),
        ),
        Err(error) => format!("was not taken, with {}: {error}", error.code.as_str()),
    };
    let paused = session.paused();
    tell(
        to,
        &format!(
            "MEASURED: from below a drive batch of the one line `{line}` against the window above \
             {went}; the session is paused after it: {paused}"
        ),
    );
}

#[test]
#[ignore = "starts Character Map on the real desktop and a second copy of this test program at medium integrity, which types one letter"]
fn a_window_of_a_program_run_as_administrator_is_read_and_typed_into_from_below() {
    let (_alone, mut platform) = desktop();
    let level = below::integrity();
    if elevated() != Some(true) || level < Some(below::HIGH) {
        println!(
            "NOT VERIFIED: this test does not run as administrator (`elevated` says {:?}, its \
             integrity level is {level:x?}), so it can start no window that is above an offhand; \
             nothing was started",
            elevated()
        );
        return;
    }
    let map = start(&mut platform);
    let came = brought_forward(&mut platform, map.window);
    let root = read(&mut platform, &map);
    // With the keyboard in the field, a letter that arrives shows there.
    let field = find(&root, Role::TextField, FIELD).handle;
    let focused = platform.act(field, &ElementAction::Focus);
    println!(
        "RAN: as administrator, at integrity level {level:x?}, Character Map is read with {} \
         elements; {came}; giving its field the keyboard said {:?}",
        all(&root).len(),
        focused.map_err(|error| error.message)
    );

    let to = std::env::temp_dir().join(format!("offhand-below-{}.txt", std::process::id()));
    let asked = format!("{}|{}", map.window.0, to.display());
    let lines = Below::start(BELOW_HALF, (BELOW, &asked)).map(|part| {
        let ended = part.ended_within(Duration::from_secs(60));
        drop(part);
        (ended, std::fs::read_to_string(&to).unwrap_or_default())
    });
    _ = std::fs::remove_file(&to);
    match lines {
        Err(why) => {
            println!("NOT VERIFIED: no copy of this test was started at medium integrity: {why}");
            return;
        }
        Ok((ended, lines)) => {
            print!("{lines}");
            if !ended {
                println!("NOT VERIFIED: the part below did not end within a minute and was ended");
            } else if lines.is_empty() {
                println!("NOT VERIFIED: the part below ended and said nothing");
            }
        }
    }
    let after = read(&mut platform, &map);
    let holds = find(&after, Role::TextField, FIELD).value.clone();
    let arrived = holds.unwrap_or_default().contains(LETTER);
    println!(
        "MEASURED: read as administrator after it, the field of the window above holds the \
         letter that was typed from below: {arrived}"
    );
}
