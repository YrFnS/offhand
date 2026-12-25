//! A run with no model set up: it does a plain command, and says of any other
//! task that nobody is there to ask.

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::Received;
use offhand_core::platform::{ElementAction, ElementHandle, Platform};
use serde_json::json;

use super::config_tests::Temporary;
use super::{Outcome, run_on};
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

fn run(name: &str, task: &str, config: &str) -> (Result<Outcome, Error>, Vec<Received>) {
    let config = Temporary::new(&format!("asked-{name}.toml"), config);
    let line = ["run", task, "--mode", "background", "--app", "mail"];
    let line = line.map(str::to_owned).into_iter();
    let line = line.chain(["--config".to_owned(), config.path()]);
    let Ok(Cli::Run(args)) = parse(line) else {
        panic!("the arguments of run parse");
    };
    let mut platform = desktop();
    let ran = run_on(
        &args,
        |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
    );
    (ran, platform.received().to_vec())
}

#[test]
fn a_plain_command_runs_with_no_model_set_up() {
    let (ran, received) = run("plain", "scroll down", "");
    let ran = ran.expect("it needs no model");
    let data = ran.to_json();
    assert_eq!(data["end"]["state"], "done", "{data}");
    assert_eq!(data["steps"][0]["plain"], true);
    assert_eq!(data["steps"][0]["lines"], json!([data["steps"][0]["said"]]));
    let text = ran.to_text();
    let said = "step 1: a plain command, no model was asked: \"scroll #5 down\"\n";
    assert!(text.contains(said), "{text}");
    let [Received::Action(ElementHandle(5), ElementAction::Scroll { .. })] = received.as_slice()
    else {
        panic!("{received:?}");
    };
}

#[test]
fn a_plain_command_that_did_not_run_has_no_model_to_go_on() {
    let (ran, received) = run("no-key", "press enter", "");
    let data = ran.expect("it starts").to_json();
    assert_eq!(data["steps"][0]["stopped"]["code"], "needs_drive", "{data}");
    assert_eq!(data["end"]["state"], "model");
    let message = data["end"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("no model is set up yet"), "{message}");
    assert!(received.is_empty());
}

#[test]
fn any_other_task_and_one_with_the_setting_off_needs_a_model() {
    let off = "[run]\nplain_commands = false";
    for (name, task, config) in [
        ("other", "scroll down and read it", ""),
        ("off", "scroll down", off),
    ] {
        let (ran, received) = run(name, task, config);
        let error = ran.err().expect(task);
        assert_eq!(error.code, ErrorCode::Unsupported, "{task}");
        assert!(received.is_empty());
    }
}
