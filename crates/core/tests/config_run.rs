//! The `[run]` settings are a contract: their names, defaults and bounds.

use offhand_core::config::{Config, Run};
use offhand_core::error::ErrorCode;

#[test]
fn the_defaults_bound_a_task_and_the_golden_file_names_each() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let run = Run {
        max_steps: 30,
        no_progress_turns: 3,
        ask_again: 2,
    };
    assert_eq!(config.run, run);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("run").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(3));
}

#[test]
fn a_file_changes_one_and_leaves_the_others() {
    let run = Config::from_toml("[run]\nmax_steps = 5")
        .expect("a valid config")
        .run;
    assert_eq!(run.max_steps, 5);
    assert_eq!(run.no_progress_turns, Run::default().no_progress_turns);
    assert_eq!(run.ask_again, Run::default().ask_again);
}

#[test]
fn each_number_is_held_to_its_bounds_by_name() {
    for (key, least, most) in [
        ("max_steps", 1_usize, 1000_usize),
        ("no_progress_turns", 1, 100),
        ("ask_again", 0, 10),
    ] {
        for inside in [least, most] {
            let text = format!("[run]\n{key} = {inside}");
            assert!(Config::from_toml(&text).is_ok(), "{text}");
        }
        let outside = [least.checked_sub(1), Some(most + 1)];
        for outside in outside.into_iter().flatten() {
            let error = Config::from_toml(&format!("[run]\n{key} = {outside}"))
                .expect_err("a value out of bounds is refused");
            assert_eq!(error.code, ErrorCode::InvalidConfig);
            assert_eq!(
                error.message,
                format!("run.{key} must be at least {least} and at most {most}")
            );
        }
    }
}

#[test]
fn a_typo_in_the_table_is_an_error() {
    let error = Config::from_toml("[run]\nmax_step = 5").expect_err("no such key");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}
