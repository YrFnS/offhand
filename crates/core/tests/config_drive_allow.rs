//! `drive.allow` and auto mode as a standing choice: both are settings,
//! and what is no setting is an error.

use offhand_core::config::{Allow, Config};
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;

#[test]
fn real_input_is_always_allowed_unless_a_file_says_otherwise() {
    let read = |text: &str| Config::from_toml(text).expect("a valid config").drive.allow;
    assert_eq!(read(""), Allow::Always);
    assert_eq!(read("[drive]\ntype_pause_millis = 1"), Allow::Always);
    assert_eq!(read("[drive]\nallow = \"always\""), Allow::Always);
    assert_eq!(read("[drive]\nallow = \"ask\""), Allow::Ask);
    assert_eq!(read("[drive]\nallow = \"never\""), Allow::Never);
}

#[test]
fn an_unknown_value_is_an_error_and_not_the_default() {
    for value in ["\"no\"", "\"Never\"", "\"\"", "false", "0", "[\"ask\"]"] {
        let text = format!("[drive]\nallow = {value}");
        let error = Config::from_toml(&text).expect_err(&text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert!(error.message.contains("allow"), "{text}: {error}");
    }
}

#[test]
fn auto_may_be_the_default_mode_and_drive_still_may_not() {
    let auto = Config::from_toml("default_mode = \"auto\"").expect("a valid config");
    assert_eq!(auto.default_mode, Mode::Auto);
    assert_eq!(Config::default().default_mode, Mode::DryRun);
    let drive = Config::from_toml("default_mode = \"drive\"\n[drive]\nallow = \"always\"");
    let refused = drive.expect_err("drive is opted into per session");
    assert_eq!(refused.code, ErrorCode::InvalidConfig);
}

#[test]
fn every_mode_is_written_as_it_is_read() {
    for mode in [
        Mode::DryRun,
        Mode::Background,
        Mode::Auto,
        Mode::Drive,
        Mode::Guide,
    ] {
        assert_eq!(mode.as_str().parse(), Ok(mode));
    }
    let error = "Auto".parse::<Mode>().expect_err("names are exact");
    assert_eq!(
        error.message,
        "unknown mode `Auto`; use dry-run, background, auto, drive or guide"
    );
}
