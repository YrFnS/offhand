//! The choice of desktop for background mode: its two names, its setting,
//! and the modes it goes with.

use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Desktops};
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;

const MODES: [Mode; 4] = [Mode::DryRun, Mode::Background, Mode::Auto, Mode::Drive];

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
fn the_setting_defaults_to_the_persons_desktop_and_takes_every_name() {
    assert_eq!(Config::default().default_desktop, Desktops::Person);
    for desktops in [Desktops::Person, Desktops::Own, Desktops::Both] {
        let name = desktops.as_str();
        let config = Config::from_toml(&format!("default_desktop = \"{name}\"")).unwrap();
        assert_eq!(config.default_desktop, desktops, "{name}");
    }
    for desktop in [Desktop::Person, Desktop::Own] {
        assert_eq!(Desktops::from(desktop).as_str(), desktop.as_str());
    }
    let error = Config::from_toml("default_desktop = \"mine\"").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}

/// Both at once is for a server: what works on one desktop refuses it, by
/// the option and by the setting, and says what to choose.
#[test]
fn a_command_on_one_desktop_refuses_both_and_says_what_to_choose() {
    let refused = [
        "both".parse::<Desktop>().unwrap_err(),
        Desktop::of_run(None, Desktops::Both, Mode::Background).unwrap_err(),
    ];
    for error in refused {
        assert_eq!(error.code, ErrorCode::InvalidArgs);
        for said in ["`offhand mcp`", "--desktop person", "--desktop own"] {
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }
    // The setting is about background mode, and what a run names outranks it.
    for mode in [Mode::DryRun, Mode::Drive] {
        let on = Desktop::of_run(None, Desktops::Both, mode);
        assert_eq!(on, Ok(Desktop::Person));
        let aside = Desktop::set_aside(None, Desktops::Both, mode);
        assert_eq!(aside, Desktop::set_aside(None, Desktop::Own, mode));
        assert!(aside.is_some());
    }
    let own = Desktop::of_run(Some(Desktop::Own), Desktops::Both, Mode::Background);
    assert_eq!(own, Ok(Desktop::Own));
}

#[test]
fn the_agents_own_desktop_goes_with_background_mode_only() {
    assert_eq!(Desktop::Own.in_mode(Mode::Background), Ok(Desktop::Own));
    // Which auto mode is there.
    assert_eq!(Desktop::Own.in_mode(Mode::Auto), Ok(Desktop::Own));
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
        assert_eq!(of_run(None, default, Mode::Auto), Ok(default));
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

/// A run that is not on the desktop asked for says so, in one sentence, and
/// a run that is says nothing.
#[test]
fn a_run_on_the_persons_desktop_says_so_when_the_agents_own_was_asked_for() {
    let (person, own) = (Desktop::Person, Desktop::Own);
    assert_eq!(person.named(), "the person's desktop");
    assert_eq!(own.named(), "the agent's own desktop");
    let aside = Desktop::set_aside;
    // The setting, with a run that names none; and the run itself.
    let drive = aside(None, own, Mode::Drive).expect("a drive run under the setting");
    assert!(drive.ends_with("drive mode runs on the person's desktop"));
    for (chosen, default) in [(None, own), (Some(own), person), (Some(own), own)] {
        let dry = aside(chosen, default, Mode::DryRun).expect("a dry run");
        assert!(dry.contains("a dry run acts on nothing"), "{dry}");
        assert_eq!(aside(chosen, default, Mode::Background), None);
        let auto = aside(chosen, default, Mode::Auto).expect("auto is another mode there");
        assert!(auto.contains("auto mode is background mode"), "{auto}");
        // Each is said of a run that `of_run` puts on the person's desktop.
        assert_eq!(Desktop::of_run(chosen, default, Mode::DryRun), Ok(person));
    }
    for mode in MODES {
        assert_eq!(aside(None, person, mode), None);
        assert_eq!(aside(Some(person), own, mode), None);
    }
}
