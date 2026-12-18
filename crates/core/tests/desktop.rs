//! The choice of desktop for background mode: its two names, its setting,
//! and the modes it goes with.

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;

const MODES: [Mode; 3] = [Mode::DryRun, Mode::Background, Mode::Drive];

#[test]
fn a_desktop_is_written_as_person_or_own() {
    for desktop in [Desktop::Person, Desktop::Own] {
        assert_eq!(desktop.as_str().parse(), Ok(desktop));
    }
    assert_eq!(Desktop::default(), Desktop::Person);
    for bad in ["", "Own", "agent", "default"] {
        let error = bad.parse::<Desktop>().unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{bad}");
        assert!(error.message.contains("person"), "{bad}");
        assert!(error.message.contains("own"), "{bad}");
    }
}

#[test]
fn the_setting_defaults_to_the_persons_desktop_and_takes_both_names() {
    assert_eq!(Config::default().default_desktop, Desktop::Person);
    let own = Config::from_toml("default_desktop = \"own\"").unwrap();
    assert_eq!(own.default_desktop, Desktop::Own);
    let person = Config::from_toml("default_desktop = \"person\"").unwrap();
    assert_eq!(person.default_desktop, Desktop::Person);
    let error = Config::from_toml("default_desktop = \"mine\"").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}

#[test]
fn the_agents_own_desktop_goes_with_background_mode_only() {
    assert_eq!(Desktop::Own.in_mode(Mode::Background), Ok(Desktop::Own));
    // A dry run acts on nothing, so the choice changes nothing.
    assert_eq!(Desktop::Own.in_mode(Mode::DryRun), Ok(Desktop::Person));
    let refused = Desktop::Own.in_mode(Mode::Drive).unwrap_err();
    assert_eq!(refused.code, ErrorCode::InvalidArgs);
    for said in [
        "background mode only",
        "--mode background",
        "--desktop person",
    ] {
        assert!(refused.message.contains(said), "{said}: {refused}");
    }
    for mode in MODES {
        assert_eq!(Desktop::Person.in_mode(mode), Ok(Desktop::Person));
    }
}

#[test]
fn a_run_that_names_no_desktop_takes_the_setting_in_background_mode_alone() {
    let of_run = Desktop::of_run;
    for default in [Desktop::Person, Desktop::Own] {
        assert_eq!(of_run(None, default, Mode::Background), Ok(default));
        // The setting speaks of background mode: it refuses no drive run.
        assert_eq!(of_run(None, default, Mode::Drive), Ok(Desktop::Person));
        assert_eq!(of_run(None, default, Mode::DryRun), Ok(Desktop::Person));
        // What the run names outranks the setting, and is held to the mode.
        let own = Some(Desktop::Own);
        assert_eq!(of_run(own, default, Mode::Background), Ok(Desktop::Own));
        assert_eq!(of_run(own, default, Mode::DryRun), Ok(Desktop::Person));
        let refused = of_run(own, default, Mode::Drive).unwrap_err();
        assert_eq!(refused.code, ErrorCode::InvalidArgs);
        for mode in MODES {
            let person = Some(Desktop::Person);
            assert_eq!(of_run(person, default, mode), Ok(Desktop::Person));
        }
    }
}
