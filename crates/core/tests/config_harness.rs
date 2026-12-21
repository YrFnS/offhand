//! The `[harness]` settings are a contract: their names, defaults and
//! bounds.

use offhand_core::config::{Config, Harness, HarnessName};
use offhand_core::error::ErrorCode;

#[test]
fn no_harness_is_the_default_and_the_golden_file_names_each_key() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let harness = Harness {
        name: HarnessName::None,
        model: String::new(),
        reply_millis: 120_000,
        standby: true,
    };
    assert_eq!(config.harness, harness);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("harness").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(4));
}

#[test]
fn a_file_names_the_harness_its_model_and_how_long_a_reply_may_take() {
    let text = "[harness]\nname = \"claude\"\nmodel = \"haiku\"\nreply_millis = 5000";
    let harness = Config::from_toml(text).expect("a valid config").harness;
    assert_eq!(harness.name, HarnessName::Claude);
    assert_eq!(
        (harness.model.as_str(), harness.reply_millis),
        ("haiku", 5000)
    );
    // Each name is written as its word.
    for name in [HarnessName::None, HarnessName::Claude, HarnessName::Codex] {
        let text = format!("[harness]\nname = \"{}\"", name.word());
        assert_eq!(
            Config::from_toml(&text).map(|config| config.harness.name),
            Ok(name)
        );
    }
}

#[test]
fn a_file_turns_the_program_started_ahead_off() {
    let text = "[harness]\nstandby = false";
    let harness = Config::from_toml(text).expect("a valid config").harness;
    assert!(!harness.standby);
    let error = Config::from_toml("[harness]\nstandby = 1").expect_err("no number");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}

#[test]
fn a_value_out_of_bounds_is_refused_by_name() {
    let long = format!("[harness]\nmodel = \"{}\"", "m".repeat(201));
    for (text, message) in [
        (
            "[harness]\nreply_millis = 0",
            "harness.reply_millis must be at least 1",
        ),
        // A model's name is one argument of the harness's program, and
        // none of that program's options.
        (
            "[harness]\nmodel = \"--dangerously-skip-permissions\"",
            "harness.model must be the name of a model: no space, and no `-` at its start",
        ),
        (
            "[harness]\nmodel = \"haiku --tools default\"",
            "harness.model must be the name of a model: no space, and no `-` at its start",
        ),
        (
            "[harness]\nmodel = \"a\\nb\"",
            "harness.model must be the name of a model: no space, and no `-` at its start",
        ),
        (&long, "harness.model must be at most 200 characters"),
    ] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert_eq!(error.message, message, "{text}");
    }
    let most = format!("[harness]\nmodel = \"{}\"", "m".repeat(200));
    assert!(Config::from_toml(&most).is_ok());
}

#[test]
fn a_typo_in_the_table_is_an_error() {
    for text in [
        "[harness]\nnam = \"claude\"",
        // A harness offhand does not know, and a known one written
        // another way.
        "[harness]\nname = \"gemini\"",
        "[harness]\nname = \"Codex\"",
        "[harness]\nname = \"\"",
    ] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}
