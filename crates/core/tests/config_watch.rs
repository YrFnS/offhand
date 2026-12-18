//! The `[watch]` settings are a contract: their names, defaults and bounds.

use offhand_core::config::{Config, Corner, Watch};
use offhand_core::desktop::Shown;
use offhand_core::error::ErrorCode;

#[test]
fn the_defaults_show_the_agents_own_desktop_and_the_golden_file_names_each() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let watch = Watch {
        show: true,
        refresh_millis: 250,
        side_pixels: 360,
        corner: Corner::BottomRight,
        on_top: true,
    };
    assert_eq!(config.watch, watch);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("watch").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(5));
}

#[test]
fn a_file_turns_the_watch_window_off_and_moves_it() {
    let text = "[watch]\nshow = false\ncorner = \"top-left\"\non_top = false\nside_pixels = 480\n";
    let watch = Config::from_toml(text).expect("a valid config").watch;
    assert!(!watch.show && !watch.on_top);
    assert_eq!((watch.corner, watch.side_pixels), (Corner::TopLeft, 480));
    assert_eq!(watch.refresh_millis, Watch::default().refresh_millis);
    for (name, corner) in [
        ("top-right", Corner::TopRight),
        ("bottom-left", Corner::BottomLeft),
        ("bottom-right", Corner::BottomRight),
    ] {
        let text = format!("[watch]\ncorner = \"{name}\"");
        assert_eq!(Config::from_toml(&text).map(|c| c.watch.corner), Ok(corner));
    }
}

#[test]
fn each_number_is_held_to_its_bounds_by_name() {
    for (key, least, most) in [("refresh_millis", 50, 1000), ("side_pixels", 200, 4000)] {
        for inside in [least, most] {
            let text = format!("[watch]\n{key} = {inside}");
            assert!(Config::from_toml(&text).is_ok(), "{text}");
        }
        for outside in [0, least - 1, most + 1] {
            let error = Config::from_toml(&format!("[watch]\n{key} = {outside}"))
                .expect_err("a value out of bounds is refused");
            assert_eq!(error.code, ErrorCode::InvalidConfig);
            assert_eq!(
                error.message,
                format!("watch.{key} must be at least {least} and at most {most}")
            );
        }
    }
}

#[test]
fn a_corner_that_is_none_and_a_key_that_is_none_are_errors() {
    for text in [
        "[watch]\ncorner = \"middle\"",
        "[watch]\ncorner = \"BottomRight\"",
        "[watch]\nshown = true",
        "[watch]\nshow = \"no\"",
    ] {
        let error = Config::from_toml(text).expect_err("not a watch setting");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}

#[test]
fn what_is_said_of_the_watch_window_is_one_sentence_each() {
    assert_eq!(
        Shown::Yes.said(),
        "the person is shown this desktop in a watch window on theirs"
    );
    assert_eq!(
        Shown::Off.said(),
        "the person is not shown this desktop: the watch window is turned off, by watch.show in \
         the config or by --no-watch"
    );
    let failed = Shown::Failed("Windows could not make the watch window: no".to_owned());
    assert_eq!(
        failed.said(),
        "the person is not shown this desktop: Windows could not make the watch window: no"
    );
}
