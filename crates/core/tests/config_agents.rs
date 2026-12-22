//! The `[agents]` settings are a contract: their names, defaults and the
//! one bound they have.

use std::path::{Path, PathBuf};

use offhand_core::config::{Agents, Config};
use offhand_core::error::ErrorCode;

#[test]
fn the_golden_file_names_each_key() {
    let config = Config::from_toml("").expect("an empty config is valid");
    assert_eq!(config.agents.folder, PathBuf::from("agents"));
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("agents").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(1));
}

#[test]
fn a_relative_folder_is_taken_from_the_shared_one_and_no_other() {
    let shared = std::env::temp_dir();
    let mut agents = Agents::default();
    agents.settle(None);
    let error = agents.whole().expect_err("nothing to take it from");
    assert_eq!(error.code, ErrorCode::Io);
    assert!(error.message.starts_with("agents.folder "), "{error}");
    agents.settle(Some(&shared));
    assert_eq!(agents.whole().expect("whole"), shared.join("agents"));
    // One that is whole stays where it is.
    agents.settle(Some(Path::new("elsewhere")));
    assert_eq!(agents.folder, shared.join("agents"));
}

#[test]
fn a_folder_with_no_name_and_a_typo_are_refused() {
    let error = Config::from_toml("[agents]\nfolder = ''").expect_err("no folder is named");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(error.message, "agents.folder must name a folder");
    for text in ["[agents]\nfolders = 'a'", "[agents]\nfolder = 1"] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}
