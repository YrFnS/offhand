//! The records of the timing log are a contract: the golden file holds
//! them, and they hold no text of the model, the screen or the lines.

use std::time::Duration;

use offhand_core::actions::parse_line;
use offhand_core::brain::{Check, End, Ended, Step, Timing, Took};
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::session::{BatchResult, Screen, Stop};

use crate::step_log;
use crate::test_desktop::golden;

pub(crate) const RUN: &str = "1766140000000-4242";

fn micros(micros: u64) -> Duration {
    Duration::from_micros(micros)
}

/// A step that looked for 1.2 ms and was answered in 3.4 ms, with what it
/// sent and how long that took, if anything.
fn timed(dispatch: Option<u64>, response: Option<u64>) -> Timing {
    Timing {
        observe: micros(1200),
        transport: None,
        inference: micros(3400),
        dispatch: dispatch.map(micros),
        response: response.map(micros),
        tokens: None,
    }
}

pub(crate) fn lines(text: &[&str]) -> Vec<offhand_core::actions::Command> {
    text.iter().map(|line| parse_line(line).unwrap()).collect()
}

/// One step of each kind, each of whose texts must stay out of the log.
fn steps() -> Vec<Step> {
    let stop = Stop {
        line: 2,
        error: Error::new(ErrorCode::Refused, "\"Send\" is risky: secret-name"),
    };
    vec![
        Step {
            said: "secret-said-1".to_owned(),
            took: Took::Nothing("secret-why".to_owned()),
            plain: false,
            pictured: false,
            timing: timed(None, None),
        },
        Step {
            said: "secret-said-2".to_owned(),
            took: Took::Lines {
                lines: lines(&["set #4 \"secret-typed\"", "click #2", "wait 50"]),
                answer: Ok(BatchResult {
                    done: 1,
                    stopped: Some(stop),
                    dropped: 1,
                    began: true,
                    screen: Screen::Changed { looks: 2 },
                    ways: Vec::new(),
                    paused: None,
                    notes: Box::default(),
                    clips: Default::default(),
                }),
            },
            plain: false,
            pictured: false,
            timing: timed(Some(800), Some(150_000)),
        },
        Step {
            said: "secret-said-3".to_owned(),
            took: Took::Lines {
                lines: lines(&["type \"secret-typed\"", "expand #8"]),
                answer: Err(Error::new(ErrorCode::StaleRef, "secret-stale")),
            },
            plain: false,
            pictured: false,
            timing: Timing {
                transport: Some(micros(900)),
                ..timed(Some(30), None)
            },
        },
        Step {
            said: "secret-said-4".to_owned(),
            took: Took::Done {
                reason: "secret-reason".to_owned(),
                check: Check::Changed,
            },
            plain: false,
            pictured: false,
            timing: timed(None, None),
        },
        Step {
            said: "secret-said-5".to_owned(),
            took: Took::Fail("secret-fail".to_owned()),
            plain: false,
            pictured: false,
            timing: timed(None, None),
        },
    ]
}

/// The lines a run of `steps()` writes.
pub(crate) fn written() -> String {
    let mut records = vec![step_log::start(RUN, Mode::Background, Desktop::Own)];
    for (index, step) in steps().iter().enumerate() {
        records.push(step_log::step(RUN, index + 1, step));
    }
    let ended = Ended {
        end: End::Failed("secret-fail".to_owned()),
        last_look: None,
    };
    records.push(step_log::end(RUN, &ended, 5));
    records.iter().map(|record| format!("{record}\n")).collect()
}

#[test]
fn the_records_are_as_the_golden_file_says() {
    assert_eq!(written(), golden("step_log.jsonl"));
}

#[test]
fn no_text_of_the_model_the_screen_or_the_lines_is_written() {
    let written = written();
    assert!(!written.contains("secret"), "{written}");
    // Nor a target of a line.
    assert!(
        !written.contains("#4") && !written.contains("#8"),
        "{written}"
    );
}
