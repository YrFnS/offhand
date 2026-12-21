//! The person's notes from the config file reach the model of `offhand
//! run`, the note of the run's window's app and no other, and nothing the
//! run prints or logs.

use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

use offhand_core::brain::{Model, ModelError, Scripted, Turn};
use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Platform;
use offhand_core::platform::fake::FakePlatform;

use super::config_tests::Temporary;
use super::{Outcome, run_streamed};
use crate::args::{Cli, parse};
use crate::test_desktop::{bare, desktop, window};

/// The instructions of every turn, oldest first.
type Shown = Rc<RefCell<Vec<String>>>;

/// The script's model, noting the instructions of each turn. Each reply
/// takes a millisecond of the scripted desktop's time, so a window scripted
/// to come later comes once the model has replied.
struct Noted {
    model: Scripted,
    shown: Shown,
    sleep: Box<dyn FnMut(Duration)>,
}

impl Model for Noted {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        self.shown.borrow_mut().push(turn.instructions.to_owned());
        (self.sleep)(Duration::from_millis(1));
        self.model.reply(turn, stopped)
    }
}

/// What a run printed as it went, what it ended as, and the instructions
/// its model was shown each turn.
pub(super) struct Ran {
    printed: String,
    outcome: Outcome,
    pub(super) shown: Vec<String>,
}

/// Runs the task with the config `config`, the replies of `script` and
/// `options` on `platform`, printing as it goes. `name` keeps the files of
/// two tests apart.
pub(super) fn run(
    name: &str,
    config: &str,
    script: &str,
    options: &[&str],
    platform: &mut FakePlatform,
) -> Ran {
    let config = Temporary::new(&format!("notes-{name}.toml"), config);
    let script = Temporary::new(&format!("notes-{name}.txt"), script);
    let (config, script) = (config.path(), script.path());
    let fixed = ["run", "open Ana's message", "--config", &config];
    let line = fixed
        .into_iter()
        .chain(["--script", &script])
        .chain(options.iter().copied());
    let Ok(Cli::Run(args)) = parse(line.map(str::to_owned)) else {
        panic!("the arguments of run parse: {options:?}");
    };
    let shown = Shown::default();
    let sleep = Box::new(platform.sleeper());
    let noted = |text: &str| Noted {
        model: Scripted::from_text(text),
        shown: Rc::clone(&shown),
        sleep,
    };
    let mut printed = Vec::new();
    let out: &mut dyn Write = &mut printed;
    let outcome = run_streamed(&args, Some(out), noted, |_: &Config, _| {
        Ok(platform as &mut dyn Platform)
    });
    let outcome = outcome.expect("the run starts");
    let printed = String::from_utf8(printed).expect("the run prints UTF-8");
    let shown = shown.borrow().clone();
    Ran {
        printed,
        outcome,
        shown,
    }
}

/// The notes of every test: for every task, for the app of the window
/// with the keyboard ("mail") and for two others on the same desktop.
const NOTES: &str = "\
[run]
instructions = \"secret-every: write dates as 2026-12-19\"

[run.app_notes]
MAIL = \"secret-mail: drafts sit in the left list\"
notepad = \"secret-notepad: never save over notes.txt\"
Calendar = \"secret-calendar\"
";

const SCRIPT: &str = "I open it.\nclick #7\n---\ndone \"opened\"\n";

#[test]
fn the_model_is_told_the_notes_for_its_windows_app_and_no_other() {
    let mut platform = desktop();
    let ran = run("person", NOTES, SCRIPT, &[], &mut platform);
    assert!(ran.outcome.done());
    assert_eq!(ran.shown.len(), 2);
    for told in &ran.shown {
        assert!(told.contains("  secret-every: write dates"), "{told}");
        assert!(
            told.contains("For the app \"MAIL\":\n  secret-mail"),
            "{told}"
        );
        assert!(!told.contains("secret-notepad"), "{told}");
        assert!(!told.contains("secret-calendar"), "{told}");
    }
}

#[test]
fn on_the_agents_own_desktop_the_window_it_takes_names_the_note() {
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    let options = ["--mode", "background", "--desktop", "own", "--app", "mail"];
    let ran = run("own", NOTES, SCRIPT, &options, &mut platform);
    assert!(ran.outcome.done());
    for told in &ran.shown {
        assert!(told.contains("secret-mail"), "{told}");
        assert!(!told.contains("secret-notepad"), "{told}");
    }
}

#[test]
fn on_the_agents_own_desktop_no_note_goes_before_the_run_has_a_window() {
    // No window is there when the run starts: Mail's comes at the model's
    // first reply, whose `open` line the run then takes it for.
    let mut platform = FakePlatform::new();
    platform.set_installed(&["Mail"]);
    let mail = window(103, "mail", "Inbox");
    platform.set_window_after(Duration::from_millis(1), mail, bare("Inbox"));
    let options = ["--mode", "background", "--desktop", "own", "--app", "mail"];
    let script = "open \"Mail\"\n---\ndone \"open\"\n";
    let ran = run("late", NOTES, script, &options, &mut platform);
    assert!(ran.outcome.done());
    let [first, second] = ran.shown.as_slice() else {
        panic!("two turns, not {}", ran.shown.len());
    };
    // `--app mail` names the app, and the run has no window of it yet.
    assert!(first.contains("  secret-every: write dates"), "{first}");
    assert!(!first.contains("secret-mail"), "{first}");
    assert!(!first.contains("For the app"), "{first}");
    assert!(
        second.contains("For the app \"MAIL\":\n  secret-mail"),
        "{second}"
    );
}

#[test]
fn no_note_is_printed_returned_or_logged_and_the_output_is_as_without_them() {
    let log = format!("offhand-run-notes-{}.jsonl", std::process::id());
    let log_path = std::env::temp_dir().join(&log);
    _ = fs::remove_file(&log_path);
    let timing = format!("\n[timing]\nlog = true\nfile = '{log}'\n");

    let mut platform = desktop();
    let with = run(
        "with",
        &format!("{NOTES}{timing}"),
        SCRIPT,
        &[],
        &mut platform,
    );
    let mut platform = desktop();
    let without = run("without", "", SCRIPT, &[], &mut platform);

    let logged = fs::read_to_string(&log_path).expect("the log was written");
    _ = fs::remove_file(&log_path);
    let json = with.outcome.to_json().to_string();
    for text in [
        &with.printed,
        &with.outcome.end_text(),
        &with.outcome.to_text(),
        &json,
        &logged,
    ] {
        assert!(!text.contains("secret"), "{text}");
    }
    // The notes change what the model is told and nothing else.
    assert_eq!(with.printed, without.printed);
    assert_eq!(with.outcome.to_text(), without.outcome.to_text());
    assert_eq!(with.outcome.to_json(), without.outcome.to_json());
    assert!(!without.shown[0].contains("notes from the person's config file"));
}

#[test]
fn a_note_too_long_stops_the_run_before_it_reads_a_screen() {
    let long = format!("[run.app_notes]\nmail = '{}'\n", "a".repeat(2001));
    let config = Temporary::new("notes-long.toml", &long);
    let script = Temporary::new("notes-long.txt", SCRIPT);
    let (config, script) = (config.path(), script.path());
    let line = ["run", "task", "--config", &config, "--script", &script];
    let Ok(Cli::Run(args)) = parse(line.into_iter().map(str::to_owned)) else {
        panic!("the arguments of run parse");
    };
    let screen =
        |_: &Config, _| -> Result<&mut dyn Platform, Error> { panic!("no screen is read") };
    let error = run_streamed(&args, None, Scripted::from_text, screen)
        .err()
        .expect("the config is refused");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert!(
        error
            .message
            .contains("run.app_notes `mail` holds 2001 characters"),
        "{}",
        error.message
    );
}
