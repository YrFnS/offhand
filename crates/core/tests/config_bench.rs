//! The `[bench]` settings are a contract: their name, default and bound.

use offhand_core::config::Config;
use offhand_core::error::ErrorCode;

#[test]
fn the_golden_file_names_the_count_of_runs() {
    let config = Config::from_toml("").expect("an empty config is valid");
    assert_eq!(config.bench.runs, 5);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("bench").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(1));
}

#[test]
fn a_file_sets_how_often_bench_measures_and_not_never() {
    let runs = |text: &str| Config::from_toml(text).map(|config| config.bench.runs);
    assert_eq!(runs("[bench]\nruns = 1"), Ok(1));
    assert_eq!(runs("[bench]\nruns = 50"), Ok(50));
    let error = runs("[bench]\nruns = 0").expect_err("nothing would be measured");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(error.message, "bench.runs must be at least 1");
    assert!(runs("[bench]\nrun = 2").is_err());
}
