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
    assert_eq!(config.limits.stdin_bytes, 4_000_000);
    assert_eq!(config.limits.snapshot_elements, 500);
    assert_eq!(config.limits.snapshot_text_chars, 80);
    assert_eq!(config.limits.snapshot_plain_text_chars, 300);
    assert_eq!(config.limits.wait_millis, 10_000);
    assert_eq!(config.limits.key_repeats, 50);
    assert_eq!(config.limits.type_chars, 10_000);
    assert_eq!(config.limits.set_chars, 10_000);
    let limits = &config.limits;
    assert_eq!((limits.scroll_steps, limits.open_names), (100, 10));
    assert_eq!((limits.session_lines, limits.session_windows), (500, 8));
    assert_eq!((limits.request_millis, limits.change_looks), (3000, 3));
    assert_eq!(config.limits.change_pause_millis, 150);
    assert_eq!(config.actions.scroll_amount, 3);
    assert_eq!(config.drive.type_pause_millis, 5);
    assert_eq!(config.drive.type_settle_millis, 200);
    assert!(config.drive.pause_on_move);
    assert_eq!(config.drive.pause_grace_millis, 300);
    assert_eq!(config.drive.pause_quiet_millis, 1000);
    assert!(!config.drive.front_tap);
    assert_eq!(config.drive.pointer_speed, 0);
    assert_eq!(config.safety.confirm_millis, 30_000);
    assert_eq!(config.safety.confirm_chars, 300);
    assert_eq!(config.safety.stop_key, "esc");
    assert_eq!(config.safety.stop_presses, 2);
    assert_eq!(config.safety.stop_millis, 600);
    assert_eq!(config.safety.stop_settle_millis, 100);
    assert_eq!(config.safety.stop_pace_millis, 30);
    assert_eq!(config.web.page_reads, 6);
    assert_eq!(config.web.page_pause_millis, 50);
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
    assert_eq!(named("actions"), Some(1));
    assert_eq!(named("drive"), Some(8));
    assert_eq!(named("limits"), Some(21));
    assert_eq!(named("safety"), Some(10));
    assert_eq!(named("web"), Some(2));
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
        "[limits]\nname_millis = -1",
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

#[test]
fn a_snapshot_limit_of_zero_is_refused_by_name() {
    for key in [
        "snapshot_elements",
        "snapshot_text_chars",
        "snapshot_plain_text_chars",
    ] {
        let error = Config::from_toml(&format!("[limits]\n{key} = 0"))
            .expect_err("a snapshot that prints nothing is no snapshot");
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        assert_eq!(error.message, format!("limits.{key} must be at least 1"));
        assert!(Config::from_toml(&format!("[limits]\n{key} = 1")).is_ok());
    }
}

#[test]
fn an_executor_setting_of_zero_is_refused_by_name() {
    for (section, key) in [
        ("actions", "scroll_amount"),
        ("limits", "wait_millis"),
        ("limits", "key_repeats"),
        ("limits", "type_chars"),
        ("limits", "set_chars"),
        ("limits", "scroll_steps"),
        ("limits", "batch_lines"),
        ("limits", "stdin_bytes"),
        ("limits", "session_lines"),
        ("limits", "session_windows"),
        ("limits", "request_millis"),
        ("safety", "confirm_millis"),
        ("safety", "confirm_chars"),
        ("safety", "stop_presses"),
        ("safety", "stop_millis"),
        ("safety", "stop_settle_millis"),
        ("safety", "stop_pace_millis"),
        ("web", "page_reads"),
    ] {
        let error = Config::from_toml(&format!("[{section}]\n{key} = 0"))
            .expect_err("a limit of nothing allows nothing");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{key}");
        assert_eq!(error.message, format!("{section}.{key} must be at least 1"));
        // With no pause between the looks for a change, which the least
        // `wait_millis` would not hold, and none between the reads for a
        // web page, which the least `request_millis` would not hold.
        // And with the least value that loads: 1, but for a setting whose
        // floor is higher.
        let one = match key {
            "confirm_chars" => 221,
            "stop_millis" => 200,
            "stop_pace_millis" => 20,
            _ => 1,
        };
        let least = format!(
            "limits.change_pause_millis = 0\nweb.page_pause_millis = 0\n{section}.{key} = {one}"
        );
        assert!(Config::from_toml(&least).is_ok(), "{key}");
    }
}

#[test]
fn a_file_sets_the_executor_settings() {
    let text = "[actions]\nscroll_amount = 5\n\n[limits]\nwait_millis = 250\nchange_pause_millis = 100\nkey_repeats = 2\ntype_chars = 40\nsession_lines = 9\nsession_windows = 3\nrequest_millis = 100\n\n[safety]\nconfirm_millis = 2000\nconfirm_chars = 250\n\n[web]\npage_pause_millis = 20\n";
    let config = Config::from_toml(text).expect("a valid config");
    assert_eq!(config.actions.scroll_amount, 5);
    assert_eq!(config.limits.wait_millis, 250);
    let limits = &config.limits;
    assert_eq!((limits.key_repeats, limits.type_chars), (2, 40));
    assert_eq!((limits.session_lines, limits.session_windows), (9, 3));
    assert_eq!(config.limits.request_millis, 100);
    assert_eq!(config.safety.confirm_millis, 2000);
    assert_eq!(config.safety.confirm_chars, 250);
    assert_eq!(config.safety.risk_keys, Config::default().safety.risk_keys);
    assert_eq!(config.limits.batch_lines, 50, "what it does not name stays");
}

#[test]
fn the_stop_key_is_one_key_with_no_modifier() {
    use offhand_core::actions::{Key, NamedKey};
    let key = |text: &str| {
        Config::from_toml(&format!("[safety]\nstop_key = \"{text}\""))
            .map(|config| config.safety.watched_key())
    };
    assert_eq!(key("esc"), Ok(Ok(Key::Named(NamedKey::Escape))));
    assert_eq!(key("F9"), Ok(Ok(Key::Named(NamedKey::F(9)))));
    assert_eq!(key("q"), Ok(Ok(Key::Char('q'))));
    for (text, why) in [
        ("ctrl+esc", "must be one key with no modifier"),
        ("nope", "is not a key: unknown key `nope`"),
        ("", "is not a key: unknown key ``"),
    ] {
        let error = key(text).expect_err("no such stop key");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert_eq!(error.message, format!("safety.stop_key `{text}` {why}"));
    }
}

#[test]
fn a_file_sets_how_the_person_stops_a_session() {
    let text = "[safety]\nstop_key = \"f12\"\nstop_presses = 3\nstop_millis = 900\nstop_settle_millis = 250\nstop_pace_millis = 45\n";
    let safety = Config::from_toml(text).expect("a valid config").safety;
    assert_eq!(safety.stop_key, "f12");
    assert_eq!((safety.stop_presses, safety.stop_millis), (3, 900));
    assert_eq!(
        (safety.stop_settle_millis, safety.stop_pace_millis),
        (250, 45)
    );
    let error = Config::from_toml("[safety]\nstop_presses = 256").expect_err("too many");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert!(error.message.contains("stop_presses"), "{}", error.message);
}

#[test]
fn a_file_sets_the_pause_between_typed_characters() {
    let pause = |text: &str| Config::from_toml(text).map(|config| config.drive.type_pause_millis);
    assert_eq!(pause("[drive]\ntype_pause_millis = 40"), Ok(40));
    assert_eq!(pause("[drive]\ntype_pause_millis = 0"), Ok(0), "no pause");
    let typo = pause("[drive]\ntype_pause = 40").expect_err("no such key");
    assert_eq!(typo.code, ErrorCode::InvalidConfig);
}

#[test]
fn a_file_sets_how_long_a_lent_key_stays_lent_after_its_last_press() {
    let settle = |text: &str| Config::from_toml(text).map(|config| config.drive.type_settle_millis);
    assert_eq!(settle("[drive]\ntype_settle_millis = 0"), Ok(0), "at once");
    assert_eq!(settle("[drive]\ntype_settle_millis = 5000"), Ok(5000));
    let error = settle("[drive]\ntype_settle_millis = 5001").expect_err("too long");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(
        error.message,
        "drive.type_settle_millis must be at most 5000"
    );
}

#[test]
fn a_file_sets_how_the_persons_own_input_pauses_a_drive_session() {
    let drive = |text: &str| Config::from_toml(text).map(|config| config.drive);
    let text = "[drive]\npause_on_move = false\npause_grace_millis = 0\npause_quiet_millis = 10000";
    let set = drive(text).expect("a valid config");
    assert!(!set.pause_on_move);
    assert_eq!(
        (set.pause_grace_millis, set.pause_quiet_millis),
        (0, 10_000)
    );
    assert_eq!(set.type_pause_millis, 5, "what it does not name stays");
    for (key, most) in [("pause_grace_millis", 1000), ("pause_quiet_millis", 10_000)] {
        let error = drive(&format!("[drive]\n{key} = {}", most + 1)).expect_err("too long");
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        assert_eq!(error.message, format!("drive.{key} must be at most {most}"));
    }
    let word = drive("[drive]\npause_on_move = \"yes\"").expect_err("not true or false");
    assert_eq!(word.code, ErrorCode::InvalidConfig);
}

#[test]
fn a_file_turns_on_the_key_window_front_presses_and_it_is_off_otherwise() {
    let tap = |text: &str| Config::from_toml(text).map(|config| config.drive.front_tap);
    assert_eq!(tap(""), Ok(false));
    assert_eq!(tap("[drive]\nfront_tap = true"), Ok(true));
    assert_eq!(tap("[drive]\nfront_tap = false"), Ok(false));
    let word = tap("[drive]\nfront_tap = \"yes\"").expect_err("not true or false");
    assert_eq!(word.code, ErrorCode::InvalidConfig);
}

#[test]
fn a_file_sets_how_a_batch_looks_for_a_change() {
    let text = "[limits]\nchange_looks = 5\nchange_pause_millis = 40\n";
    let limits = Config::from_toml(text).expect("a valid config").limits;
    assert_eq!((limits.change_looks, limits.change_pause_millis), (5, 40));
    let off = "[limits]\nchange_looks = 0\nchange_pause_millis = 0\n";
    let limits = Config::from_toml(off).expect("no look, no pause").limits;
    assert_eq!((limits.change_looks, limits.change_pause_millis), (0, 0));
}

#[test]
fn the_looks_for_a_change_are_bounded() {
    let limits = |looks: u32, pause: u32, wait: u32| {
        Config::from_toml(&format!(
            "[limits]\nchange_looks = {looks}\nchange_pause_millis = {pause}\nwait_millis = {wait}"
        ))
        .map(|_| ())
        .map_err(|error| (error.code, error.message))
    };
    let refused = |message: &str| Err((ErrorCode::InvalidConfig, message.to_owned()));
    let too_long = |pauses: u64, wait: u32| {
        refused(&format!(
            "limits.change_looks and limits.change_pause_millis make a batch pause {pauses} ms \
             between its looks, longer than the {wait} ms of limits.wait_millis; lower one of \
             the two, or raise limits.wait_millis"
        ))
    };
    // Three looks pause twice, and never longer than one `wait` line may.
    assert_eq!(limits(3, 5000, 10_000), Ok(()));
    assert_eq!(limits(3, 5001, 10_000), too_long(10_002, 10_000));
    assert_eq!(limits(3, 150, 300), Ok(()), "the default looks");
    assert_eq!(limits(3, 150, 299), too_long(300, 299));
    // No look and one look pause never.
    assert_eq!(limits(0, u32::MAX, 1), Ok(()));
    assert_eq!(limits(1, u32::MAX, 1), Ok(()));
    assert_eq!(limits(2, u32::MAX, u32::MAX), Ok(()));
    assert_eq!(
        limits(3, u32::MAX, u32::MAX),
        too_long(2 * u64::from(u32::MAX), u32::MAX)
    );
    // Without a pause the looks still cost the app its answers.
    assert_eq!(limits(20, 0, 1), Ok(()));
    let too_many = refused("limits.change_looks must be at most 20");
    assert_eq!(limits(21, 0, 10_000), too_many);
    assert_eq!(limits(u32::MAX, u32::MAX, u32::MAX), too_many);
    // A `wait_millis` set below what the default looks pause is refused too.
    let low = Config::from_toml("[limits]\nwait_millis = 299").expect_err("too short");
    assert_eq!(Err((low.code, low.message)), too_long(300, 299));
}

#[test]
fn a_file_sets_how_many_app_names_an_open_error_lists_and_may_set_none() {
    let names = |text: &str| Config::from_toml(text).map(|config| config.limits.open_names);
    assert_eq!(names("[limits]\nopen_names = 3"), Ok(3));
    assert_eq!(names("[limits]\nopen_names = 0"), Ok(0), "no name");
    for text in [
        "[limits]\nopen_names = -1",
        "[limits]\nopen_names = \"all\"",
        "[limits]\nopen_name = 3",
    ] {
        let error = names(text).expect_err("no such count of names");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}

#[test]
fn a_file_sets_how_a_snapshot_waits_for_a_web_page() {
    let web = |text: &str| Config::from_toml(text).map(|config| config.web);
    let set = web("[web]\npage_reads = 1\npage_pause_millis = 0").expect("a valid config");
    assert_eq!((set.page_reads, set.page_pause_millis), (1, 0));
    let typo = web("[web]\npage_read = 2").expect_err("no such key");
    assert_eq!(typo.code, ErrorCode::InvalidConfig);
}

#[test]
fn the_reads_for_a_web_page_are_bounded() {
    let web = |reads: u32, pause: u32, request: u32| {
        Config::from_toml(&format!(
            "limits.request_millis = {request}\nweb.page_reads = {reads}\nweb.page_pause_millis = {pause}"
        ))
        .map(|_| ())
        .map_err(|error| (error.code, error.message))
    };
    let refused = |message: &str| Err((ErrorCode::InvalidConfig, message.to_owned()));
    let too_long = |pauses: u64, request: u32| {
        refused(&format!(
            "web.page_reads and web.page_pause_millis make a snapshot pause {pauses} ms between \
             its reads, longer than the {request} ms of limits.request_millis; lower one of the \
             two, or raise limits.request_millis"
        ))
    };
    // Six reads pause five times, and never longer than one request may take.
    assert_eq!(web(6, 600, 3000), Ok(()));
    assert_eq!(web(6, 601, 3000), too_long(3005, 3000));
    assert_eq!(web(6, 50, 250), Ok(()), "the default reads");
    assert_eq!(web(6, 50, 249), too_long(250, 249));
    // One read pauses never.
    assert_eq!(web(1, u32::MAX, 1), Ok(()));
    assert_eq!(web(2, u32::MAX, u32::MAX), Ok(()));
    assert_eq!(
        web(3, u32::MAX, u32::MAX),
        too_long(2 * u64::from(u32::MAX), u32::MAX)
    );
    // Without a pause each read is still a request that may take that long.
    assert_eq!(web(20, 0, 1), Ok(()));
    let too_many = refused("web.page_reads must be at most 20");
    assert_eq!(web(21, 0, 3000), too_many);
    assert_eq!(web(u32::MAX, u32::MAX, u32::MAX), too_many);
    // A `request_millis` set below what the default reads pause is refused too.
    let low = Config::from_toml("[limits]\nrequest_millis = 249").expect_err("too short");
    assert_eq!(Err((low.code, low.message)), too_long(250, 249));
}

#[test]
fn stdin_bytes_has_a_most_that_a_config_cannot_raise() {
    let config = |bytes: i64| Config::from_toml(&format!("[limits]\nstdin_bytes = {bytes}"));
    let most = config(64_000_000).expect("the most is taken");
    assert_eq!(most.limits.stdin_bytes, 64_000_000);
    for bytes in [64_000_001, i64::MAX] {
        let error = config(bytes).expect_err("more than the most");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{bytes}");
        assert_eq!(error.message, "limits.stdin_bytes must be at most 64000000");
    }
}

#[test]
fn a_file_sets_how_fast_the_pointer_travels_and_0_jumps() {
    let speed = |text: &str| Config::from_toml(text).map(|config| config.drive.pointer_speed);
    assert_eq!(speed(""), Ok(0), "it jumps unless a file says otherwise");
    assert_eq!(speed("[drive]\npointer_speed = 0"), Ok(0));
    assert_eq!(speed("[drive]\npointer_speed = 100"), Ok(100));
    assert_eq!(speed("[drive]\npointer_speed = 1500"), Ok(1500));
    assert_eq!(speed("[drive]\npointer_speed = 20000"), Ok(20_000));
    for out in [1, 99, 20_001, i64::from(u32::MAX)] {
        let error = speed(&format!("[drive]\npointer_speed = {out}")).expect_err("out of bounds");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{out}");
        assert_eq!(
            error.message,
            "drive.pointer_speed must be 0, which jumps, or from 100 to 20000 screen points per \
             second"
        );
    }
    let below = speed("[drive]\npointer_speed = -1").expect_err("not a speed");
    assert_eq!(below.code, ErrorCode::InvalidConfig);
}
