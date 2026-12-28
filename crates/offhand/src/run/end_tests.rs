//! How a run ends: the word `--json` gives each end, and the exit code,
//! which is 0 for a task that was done and for no other end.

use offhand_core::brain::{End, ModelError};
use offhand_core::config::Run;
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;
use serde_json::Value;

use super::Outcome;
use super::config_tests::run_with;
use crate::test_desktop::{desktop, golden, printed, printed_as};

/// One run of each end, oldest variant first, both kinds of model error.
fn every_end() -> Vec<End> {
    vec![
        End::Done("saved".to_owned()),
        End::Failed("no Save button".to_owned()),
        End::Steps,
        End::Time,
        End::NoProgress,
        End::NoCommand,
        End::NeedsConfirm("\"Send\" matches the risk word `send`".to_owned()),
        End::Stopped,
        End::Paused,
        End::Model(ModelError::Final("the script ran out".to_owned())),
        End::Model(ModelError::Transient("busy".to_owned())),
    ]
}

/// Where `end` stands in `every_end`, by its variant. A new variant stops
/// the build here, and the test below then wants it in the list.
const fn place(end: &End) -> usize {
    match end {
        End::Done(_) => 0,
        End::Failed(_) => 1,
        End::Steps => 2,
        End::Time => 3,
        End::NoProgress => 4,
        End::NoCommand => 5,
        End::NeedsConfirm(_) => 6,
        End::Stopped => 7,
        End::Paused => 8,
        End::Model(ModelError::Final(_)) => 9,
        End::Model(ModelError::Transient(_)) => 10,
    }
}

fn ended(end: End) -> Outcome {
    Outcome {
        mode: Mode::Background,
        desktop: Desktop::Person,
        aside: None,
        task: "save the draft".to_owned(),
        steps: Vec::new(),
        new_tasks: Vec::new(),
        end,
        bounds: Run::default(),
    }
}

#[test]
fn the_list_holds_every_end() {
    let places: Vec<usize> = every_end().iter().map(place).collect();
    assert_eq!(places, (0..11).collect::<Vec<_>>());
}

#[test]
fn only_a_task_that_was_done_ends_with_zero() {
    for end in every_end() {
        let is_done = place(&end) == 0;
        assert_eq!(ended(end.clone()).done(), is_done, "{end:?}");
    }
}

#[test]
fn the_json_is_ok_only_for_a_task_that_was_done_and_holds_every_run() {
    for end in every_end() {
        let ran = ended(end.clone());
        let (done, data) = (ran.done(), ran.to_json());
        let (json, code) = printed_as("run", data.clone(), done);
        let json: Value = serde_json::from_str(&json).unwrap();
        assert_eq!((&json["ok"], code), (&done.into(), u8::from(!done)));
        assert_eq!(json["data"], data, "{end:?}");
        assert!(json["error"].is_null(), "{end:?}");
    }
}

#[test]
fn the_word_of_each_end_is_stable() {
    let words: String = every_end()
        .into_iter()
        .map(|end| {
            let data = ended(end).to_json();
            format!("{}\n", data["end"]["state"].as_str().unwrap_or_default())
        })
        .collect();
    assert_eq!(words, golden("run_end_states.txt"));
}

#[test]
fn a_run_that_was_done_prints_its_json_as_the_golden_file_says() {
    let mut platform = desktop();
    let script = "I open the message.\nclick #7\n---\ndone \"the message is open\"\n";
    let ran = run_with("golden", "", script, &[], &mut platform);
    assert!(ran.done());
    assert_eq!(printed("run", ran.to_json()), golden("run_done.json"));
}
