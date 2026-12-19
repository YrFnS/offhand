//! The config file reaches the run: each table, and the risk rules, by an
//! effect that only it has.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle, Platform};

use super::{Outcome, run_on};
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

/// A file in the temporary folder, removed when the test ends.
pub(super) struct Temporary(PathBuf);

impl Temporary {
    pub(super) fn new(name: &str, text: &str) -> Self {
        let name = format!("offhand-run-config-{}-{name}", std::process::id());
        let file = std::env::temp_dir().join(name);
        fs::write(&file, text).expect("the temporary folder takes a file");
        Self(file)
    }

    pub(super) fn path(&self) -> String {
        self.0.display().to_string()
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

/// Runs the task with the config `config`, the replies of `script` and
/// `options` on `platform`. `name` keeps the files of two tests apart.
pub(super) fn run_with(
    name: &str,
    config: &str,
    script: &str,
    options: &[&str],
    platform: &mut FakePlatform,
) -> Outcome {
    let config = Temporary::new(&format!("{name}.toml"), config);
    let script = Temporary::new(&format!("{name}.txt"), script);
    let (config, script) = (config.path(), script.path());
    let fixed = [
        "run",
        "open Ana's message",
        "--config",
        &config,
        "--script",
        &script,
    ];
    let line = fixed.into_iter().chain(options.iter().copied());
    let Ok(Cli::Run(args)) = parse(line.map(str::to_owned)) else {
        panic!("the arguments of run parse: {options:?}");
    };
    let outcome = run_on(&args, |_: &Config, _| Ok(platform as &mut dyn Platform));
    outcome.expect("the run starts")
}

fn press(handle: u64) -> Received {
    Received::Action(ElementHandle(handle), ElementAction::Press)
}

const BACKGROUND: [&str; 4] = ["--mode", "background", "--app", "mail"];

#[test]
fn the_run_table_bounds_the_task_and_is_named_in_its_end() {
    let mut platform = desktop();
    let script = "click #7\n---\nclick #7\n---\ndone \"opened\"\n";
    let ran = run_with("run", "[run]\nmax_steps = 1\n", script, &[], &mut platform);
    let data = ran.to_json();
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(1));
    assert_eq!(data["end"]["state"], "max_steps");
    let said = data["end"]["message"].as_str().unwrap_or_default();
    assert!(
        said.contains("the 1 replies run.max_steps allows"),
        "{said}"
    );
}

#[test]
fn the_limits_table_bounds_both_a_reply_and_the_session() {
    let mut platform = desktop();
    let config = "[limits]\nbatch_lines = 1\nsession_lines = 1\n";
    let script = "click #7\nclick #7\n---\nclick #7\n---\nclick #7\n---\nfail \"used up\"\n";
    let ran = run_with("limits", config, script, &BACKGROUND, &mut platform);
    let data = ran.to_json();
    // The reply's bound is the loop's, the session's is the session's.
    assert_eq!(data["steps"][0]["why"], "it holds more than 1 lines");
    assert_eq!(data["steps"][1]["done"], 1);
    assert_eq!(data["steps"][2]["stopped"]["code"], "refused");
    assert_eq!(platform.received(), [press(7)]);
}

#[test]
fn the_risk_rules_put_a_line_to_the_person() {
    let mut platform = desktop();
    // `#7` is "Hello from Ana", which no default risk word matches.
    let config = "[safety]\nrisk_words = [\"hello\"]\n";
    let ran = run_with("risk", config, "click #7\n", &BACKGROUND, &mut platform);
    assert!(platform.received().is_empty());
    assert_eq!(platform.asked().len(), 1);
    let data = ran.to_json();
    assert_eq!(data["end"]["state"], "needs_confirm");
    let said = data["end"]["message"].as_str().unwrap_or_default();
    assert!(said.ends_with("matches the risk word `hello`"), "{said}");
}

#[test]
fn the_safety_table_sets_how_long_a_question_waits() {
    let mut platform = desktop();
    // `#2` is Send, and nobody sits at the scripted desktop.
    let config = "[safety]\nconfirm_millis = 1234\n";
    let ran = run_with("safety", config, "click #2\n", &BACKGROUND, &mut platform);
    assert_eq!(platform.asked()[0].1, Duration::from_millis(1234));
    let data = ran.to_json();
    let said = data["end"]["message"].as_str().unwrap_or_default();
    assert!(
        said.contains("nobody at the machine answered within 1234 ms"),
        "{said}"
    );
}

#[test]
fn the_drive_table_sets_when_the_persons_input_pauses_the_run() {
    let script = "click #7\n---\nfail \"went on\"\n";
    let options = ["--mode", "drive", "--app", "mail"];
    let state = |config: &str, name: &str| {
        let mut platform = desktop();
        // The person moves the mouse as the first batch begins.
        platform.person().acts_after(0, Duration::ZERO);
        let ran = run_with(name, config, script, &options, &mut platform);
        ran.to_json()["end"]["state"].clone()
    };
    // At the default grace the hand that started the run does not pause
    // it; with none it does.
    assert_eq!(state("", "drive-default"), "failed");
    let none = "[drive]\npause_grace_millis = 0\n";
    assert_eq!(state(none, "drive-none"), "paused");
}
