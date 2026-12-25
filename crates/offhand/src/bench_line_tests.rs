//! `offhand bench --line`: what it runs, how often, and what it refuses.

use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{Answer, ElementAction, ElementHandle};
use serde_json::{Value, json};

use crate::agents_tests::shared_folder;
use crate::args::{Cli, parse};
use crate::bench::run;
use crate::bench_tests::pictured;

/// Two runs with `line` on the mail window, on a clock where every step
/// takes a millisecond.
fn bench(platform: &mut FakePlatform, line: &str) -> Result<(String, Value), Error> {
    let options = ["bench", "--app", "mail", "--runs", "2", "--line", line];
    let Cli::Bench(args) = parse(options.map(str::to_owned).into_iter())? else {
        panic!("expected bench");
    };
    let mut config = Config::default();
    config.agents.settle(shared_folder().as_deref());
    let mut now = Duration::ZERO;
    let mut steady = || {
        now += Duration::from_millis(1);
        now
    };
    run(&args, &config, platform, &mut steady)
}

#[test]
fn a_line_is_run_and_timed_once_in_each_run() {
    let mut platform = pictured();
    let line = "click \"Invoice due\"";
    let (text, data) = bench(&mut platform, line).unwrap();
    let press = Received::Action(ElementHandle(6), ElementAction::Press);
    assert_eq!(platform.received(), [press.clone(), press]);
    assert_eq!(data["line"], line);
    let time = json!({ "fastest": 1.0, "median": 1.0, "slowest": 1.0 });
    assert_eq!(data["millis"]["line"], time);
    assert_eq!(
        text.lines().last(),
        Some("line           1.000      1.000      1.000")
    );
}

#[test]
fn the_safety_gate_and_the_mode_hold_for_it_as_for_every_line() {
    // Nobody answers, so nothing is pressed.
    let mut platform = pictured();
    platform.answer(Answer::TimedOut);
    let error = bench(&mut platform, "click \"Send\"").unwrap_err();
    assert_eq!(error.code, ErrorCode::NeedsConfirm);
    assert_eq!(platform.asked().len(), 1);
    assert!(platform.received().is_empty());
    // It never takes the person's own mouse.
    let error = bench(&mut platform, "click \"Invoice due\" right").unwrap_err();
    assert_eq!(error.code, ErrorCode::NeedsDrive);
    assert!(platform.received().is_empty());
}

#[test]
fn a_line_that_names_no_element_is_refused_before_anything_is_read() {
    for line in ["click #6", "move 10,10", "type \"x\"", "key tab", "wait 5"] {
        let mut platform = pictured();
        platform.fail_next(Error::new(ErrorCode::Io, "the window was read"));
        let error = bench(&mut platform, line).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{line}");
        assert!(error.message.contains("names its element"), "{error}");
    }
    let error = bench(&mut pictured(), "fly \"Send\"").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidCommand);
}
