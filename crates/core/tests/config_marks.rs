//! The `[marks]` settings are a contract: their names, defaults and bounds.

use offhand_core::config::{Config, Corner, Marks};
use offhand_core::error::ErrorCode;

#[test]
fn nothing_is_drawn_unless_the_file_says_so_and_the_golden_file_names_each() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let marks = Marks {
        next_action: false,
        before_millis: 400,
        state: false,
        corner: Corner::TopRight,
        shapes_most: 50,
        text_chars: 120,
        stay_seconds: 30,
        say_corner: Corner::BottomLeft,
    };
    assert_eq!(config.marks, marks);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("marks").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(8));
}

#[test]
fn a_frame_stands_for_five_seconds_at_most() {
    let config = |text: &str| Config::from_toml(text);
    for millis in [0, 5000] {
        let text = format!("[marks]\nnext_action = true\nbefore_millis = {millis}");
        let marks = config(&text).expect("a valid config").marks;
        assert_eq!((marks.next_action, marks.before_millis), (true, millis));
    }
    let over = config("[marks]\nbefore_millis = 5001").expect_err("too long");
    assert_eq!(over.code, ErrorCode::InvalidConfig);
    assert!(over.message.contains("marks.before_millis"), "{over}");
}

#[test]
fn what_an_agent_draws_has_bounds_that_no_setting_lifts() {
    let config = |text: &str| Config::from_toml(text);
    for (key, most) in [
        ("shapes_most", 200),
        ("text_chars", 240),
        ("stay_seconds", 600),
    ] {
        for value in [1, most] {
            let set = config(&format!("[marks]\n{key} = {value}"));
            assert!(set.is_ok(), "{key} = {value}");
        }
        for value in [0, most + 1] {
            let refused = config(&format!("[marks]\n{key} = {value}")).expect_err("out of bounds");
            assert_eq!(refused.code, ErrorCode::InvalidConfig, "{key} = {value}");
            assert!(refused.message.contains(key), "{refused}");
        }
    }
}

#[test]
fn the_text_of_say_is_in_another_corner_than_the_bar() {
    let same = Config::from_toml("[marks]\ncorner = \"bottom-left\"").expect_err("one corner");
    assert_eq!(same.code, ErrorCode::InvalidConfig);
    assert!(same.message.contains("marks.say_corner"), "{same}");
    let apart = "[marks]\ncorner = \"bottom-left\"\nsay_corner = \"top-left\"";
    assert!(Config::from_toml(apart).is_ok());
}
