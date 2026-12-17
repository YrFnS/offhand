//! Config keys are a contract: defaults, overrides and rejected typos.

use offhand_core::config::Config;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;

#[test]
fn an_empty_file_is_the_defaults() {
    let config = Config::from_toml("").expect("an empty config is valid");
    assert_eq!(config, Config::default());
    assert_eq!(config.default_mode, Mode::DryRun);
    assert_eq!(config.limits.batch_lines, 50);
    assert!(config.risk_rules().is_ok());
}

#[test]
fn the_defaults_are_the_golden_file() {
    let golden = include_str!("golden/defaults.toml");
    let config = Config::from_toml(golden).expect("the golden defaults are valid");
    assert_eq!(config, Config::default());
    // The golden file names every key, so a new key must be added to it.
    let named = |section: &str| {
        golden
            .parse::<toml::Table>()
            .expect("the golden defaults are TOML")
            .get(section)
            .and_then(|value| value.as_table().map(toml::Table::len))
    };
    assert_eq!(named("limits"), Some(1));
    assert_eq!(named("safety"), Some(3));
}

#[test]
fn a_file_overrides_only_what_it_names() {
    let text = "default_mode = \"background\"\n\n[limits]\nbatch_lines = 5\n\n[safety]\nrisk_words = [\"حذف\"]\n";
    let config = Config::from_toml(text).expect("a valid config");
    assert_eq!(config.default_mode, Mode::Background);
    assert_eq!(config.limits.batch_lines, 5);
    assert_eq!(config.safety.risk_words, ["حذف"]);
    assert_eq!(config.safety.risk_keys, Config::default().safety.risk_keys);
}

#[test]
fn a_typo_is_an_error_not_a_silent_default() {
    for text in [
        "defualt_mode = \"drive\"",
        "[limits]\nbatch_line = 5",
        "default_mode = \"turbo\"",
        "[safety]\nrisk_words = \"send\"",
        "[safety]\nrisk_keys = [\"ctrl+nope\"]",
        // Drive is opted into per run, never as a standing default.
        "default_mode = \"drive\"",
    ] {
        let error = Config::from_toml(text).expect_err("the config is invalid");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}
