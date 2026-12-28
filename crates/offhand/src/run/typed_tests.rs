//! Lines typed during a run: which are taken, and what the run prints of them.

use std::io::Cursor;
use std::sync::mpsc::{Sender, channel};

use offhand_core::output;
use serde_json::{Value, json};

use super::typed::{Typed, foreground};
use super::{Outcome, run_watched};
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

/// A text that hangs up on `typed` when the reader it is in is let go of.
struct Text {
    text: &'static str,
    _held: Sender<()>,
}

impl AsRef<[u8]> for Text {
    fn as_ref(&self) -> &[u8] {
        self.text.as_bytes()
    }
}

/// What is typed in `text`, once all of it is read.
fn typed(text: &'static str) -> Typed {
    let (held, let_go) = channel();
    let typed = Typed::from(move || Cursor::new(Text { text, _held: held }));
    // The thread that reads lets go of the text after it handed over the
    // last line. A fixed time to wait is one a busy machine outlasts.
    assert!(let_go.recv().is_err(), "nothing is sent, so it hung up");
    typed
}

#[test]
fn the_last_line_counts_once_and_blank_ones_never() {
    let lines = typed("one\n\n  two  \n   \n");
    assert_eq!(lines.last().as_deref(), Some("two"));
    assert_eq!(lines.last(), None);
    assert!(lines.listens());
    assert_eq!(typed("\n").last(), None);
    assert!(!Typed::nothing().listens());
}

#[test]
fn a_process_in_the_background_of_its_terminal_does_not_read_it() {
    let front = "41 (off (hand) x) S 40 41 40 34816 41 4194304 0";
    assert!(foreground(front));
    assert!(!foreground("41 (offhand) S 40 41 40 34816 77 4194304 0"));
    // With no terminal the last of them is -1.
    assert!(!foreground("41 (offhand) S 40 41 40 0 -1 0"));
    assert!(!foreground(""));
}

/// Runs a task whose person has typed another one before its first step.
fn run(options: &[&str]) -> (String, Value) {
    let script = format!("{}/tests/fixtures/run_done.txt", env!("CARGO_MANIFEST_DIR"));
    let config = format!("{}/tests/fixtures/empty.toml", env!("CARGO_MANIFEST_DIR"));
    let line = ["run", "the first", "--script", &script, "--config", &config];
    let line = line.iter().chain(&["--app", "mail"]).chain(options);
    let Ok(Cli::Run(args)) = parse(line.map(|&part| part.to_owned())) else {
        panic!("the arguments of run parse");
    };
    let mut out = Vec::new();
    let typed = typed("the second\n");
    let make = |_: &_, _| Ok((Box::new(desktop()) as Box<_>, None));
    let to = (!args.json).then_some(&mut out as &mut dyn std::io::Write);
    let (result, _) = run_watched(&args, to, &typed, make);
    let (_, data) = result.expect("the run starts");
    (String::from_utf8(out).expect("text"), data)
}

#[test]
fn a_run_says_that_it_takes_a_new_task_and_when_it_took_one() {
    let (text, _) = run(&[]);
    let mut lines = text.lines().skip(1);
    let hint = "to change the task, type a new one and press Enter";
    assert_eq!(lines.next(), Some(hint), "{text}");
    assert_eq!(lines.next(), Some("new task: \"the second\""));
    assert!(lines.next().is_some_and(|line| line.starts_with("step 1:")));

    let (lines, _) = run(&["--json-lines"]);
    let second = lines.lines().nth(1).expect("a second line");
    let event = json!({ "event": "task", "task": "the second" });
    assert_eq!(second, output::success("run", event).to_string());

    let (_, data) = run(&["--json"]);
    let wanted = json!([{ "after_step": 0, "task": "the second" }]);
    assert_eq!(data["task"], "the first");
    assert_eq!(data["new_tasks"], wanted);
}

#[test]
fn the_text_of_the_whole_run_has_a_new_task_in_its_place() {
    use offhand_core::brain::{End, Step, Took};
    let step = |said: &str| Step {
        said: said.to_owned(),
        plain: false,
        took: Took::Nothing("none".to_owned()),
        pictured: false,
        timing: offhand_core::brain::Timing::default(),
    };
    let ran = Outcome {
        mode: offhand_core::modes::Mode::DryRun,
        desktop: offhand_core::desktop::Desktop::Person,
        aside: None,
        task: "first".to_owned(),
        steps: vec![step("a"), step("b")],
        new_tasks: vec![(1, "second".to_owned())],
        end: End::Steps,
        bounds: offhand_core::config::Run::default(),
    };
    let text = ran.to_text();
    let at = |what: &str| text.find(what).expect(what);
    assert!(at("step 1:") < at("new task: \"second\""));
    assert!(at("new task: \"second\"") < at("step 2:"));
}
