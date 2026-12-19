//! The `[timing]` settings are a contract: their names, defaults and the
//! one bound they have.

use std::path::PathBuf;

use offhand_core::config::{Config, TimingLog};
use offhand_core::error::ErrorCode;

#[test]
fn the_log_is_off_by_default_and_the_golden_file_names_each_key() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let timing = TimingLog {
        log: false,
        file: PathBuf::from("timing.jsonl"),
    };
    assert_eq!(config.timing, timing);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("timing").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(2));
}

#[test]
fn a_file_turns_the_log_on_and_names_where_it_goes() {
    let text = "[timing]\nlog = true\nfile = 'logs/steps.jsonl'";
    let timing = Config::from_toml(text).expect("a valid config").timing;
    assert!(timing.log);
    assert_eq!(timing.file, PathBuf::from("logs/steps.jsonl"));
    let only = Config::from_toml("[timing]\nlog = true").expect("a valid config");
    assert_eq!(only.timing.file, TimingLog::default().file);
}

#[test]
fn an_empty_file_name_is_refused_by_name() {
    let error = Config::from_toml("[timing]\nfile = ''").expect_err("no file is named");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(error.message, "timing.file must name a file");
}

#[test]
fn a_typo_in_the_table_is_an_error() {
    for text in ["[timing]\nlogs = true", "[timing]\nlog = \"yes\""] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}
