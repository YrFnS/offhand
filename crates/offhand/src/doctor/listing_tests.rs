use crate::doctor::listing::{Acting, Unread};
use crate::doctor::{ConfigFact, DisplayServer, Report};
use crate::test_desktop::{golden, is_clean, printed_as};

pub(super) fn found(x11: Option<(&str, Result<(), &str>)>, wayland: bool) -> DisplayServer {
    let owned = |(named, answers): (&str, Result<(), &str>)| {
        (named.to_owned(), answers.map_err(str::to_owned))
    };
    DisplayServer {
        x11: x11.map(owned),
        wayland,
        reading: None,
        no_bridge: None,
        acting: None,
        own_desktop: Ok(()),
    }
}

/// An X server that can do everything acting needs.
pub(super) fn capable() -> Acting {
    Acting {
        xwayland: Ok(false),
        xtest: Some(Ok(())),
        xinput: Some(Ok(())),
        stop_key: Some(Ok(())),
        windows: Ok(()),
        pictures: Ok(true),
    }
}

/// The same where drive mode does not get its checks.
fn unprobed(xwayland: Result<bool, String>) -> Acting {
    Acting {
        xwayland,
        xtest: None,
        xinput: None,
        stop_key: None,
        ..capable()
    }
}

/// A working X server and bus, with `acting` found of the server.
pub(super) fn acting(acting: Acting) -> DisplayServer {
    DisplayServer {
        acting: Some(Ok(acting)),
        ..reading(Ok(true))
    }
}

/// An X server that answers, and what was found of the accessibility bus.
pub(super) fn reading(found_of_the_bus: Result<bool, Unread>) -> DisplayServer {
    DisplayServer {
        reading: Some(found_of_the_bus),
        acting: Some(Ok(capable())),
        ..found(Some((":0", Ok(()))), true)
    }
}

pub(super) fn unread(session_bus: bool, installed: bool, error: &str) -> Result<bool, Unread> {
    Err(Unread {
        session_bus,
        installed,
        error: error.to_owned(),
    })
}

fn no_session_bus(error: &str) -> Result<bool, Unread> {
    unread(false, true, error)
}

fn silent(error: &str) -> Result<bool, Unread> {
    unread(true, true, error)
}

fn cases() -> [(&'static str, DisplayServer); 17] {
    let refused = "I/O error: No such file or directory (os error 2)";
    let unset = "neither DBUS_SESSION_BUS_ADDRESS nor XDG_RUNTIME_DIR is set";
    let late = "the D-Bus bus stopped answering: no answer within 3000 ms (limits.request_millis)";
    [
        ("doctor_linux_x11", reading(Ok(true))),
        (
            "doctor_linux_refused",
            found(Some((":7", Err(refused))), false),
        ),
        ("doctor_linux_wayland", found(None, true)),
        ("doctor_linux_no_display", found(None, false)),
        ("doctor_linux_reading_off", reading(Ok(false))),
        (
            "doctor_linux_no_session_bus",
            reading(no_session_bus(unset)),
        ),
        (
            "doctor_linux_reading_not_installed",
            reading(unread(true, false, "")),
        ),
        ("doctor_linux_reading_silent", reading(silent(late))),
        ("doctor_linux_xwayland", acting(unprobed(Ok(true)))),
        (
            "doctor_linux_xwayland_no_window_list",
            acting(Acting {
                windows: Err("this desktop publishes no window list".to_owned()),
                ..unprobed(Ok(true))
            }),
        ),
        (
            "doctor_linux_xwayland_unknown",
            acting(unprobed(Err(
                "the X server stopped answering: broken pipe".to_owned()
            ))),
        ),
        (
            "doctor_linux_acting_not_asked",
            DisplayServer {
                acting: Some(Err("no X server took a connection at DISPLAY=:0".to_owned())),
                ..reading(Ok(true))
            },
        ),
        (
            "doctor_linux_no_at_bridge",
            DisplayServer {
                no_bridge: Some("1".to_owned()),
                ..reading(Ok(true))
            },
        ),
        (
            "doctor_linux_no_xtest",
            acting(Acting {
                xtest: Some(Err("this X server has no XTEST extension".to_owned())),
                ..capable()
            }),
        ),
        (
            "doctor_linux_no_xinput",
            acting(Acting {
                xinput: Some(Err("this X server has XInput 2.0".to_owned())),
                ..capable()
            }),
        ),
        (
            "doctor_linux_no_stop_key",
            acting(Acting {
                stop_key: Some(Err("the keyboard has no such key".to_owned())),
                ..capable()
            }),
        ),
        (
            "doctor_linux_no_window_manager",
            acting(Acting {
                windows: Err("no window manager runs on this X server".to_owned()),
                pictures: Ok(false),
                ..capable()
            }),
        ),
    ]
}

pub(super) fn report(display: &DisplayServer) -> Report {
    Report::of_linux(&ConfigFact::Defaults, display, "esc")
}

#[test]
fn the_text_is_frozen() {
    for (name, display) in cases() {
        let text = report(&display).to_text();
        assert_eq!(text, golden(&format!("{name}.txt")), "{name}");
    }
}

#[test]
fn the_json_is_frozen() {
    for (name, display) in cases() {
        let report = report(&display);
        // As on every system: a problem ends with 1 and is not `ok`.
        let failed = report.problems() > 0;
        let (json, code) = printed_as("doctor", report.to_json(), !failed);
        assert_eq!(json, golden(&format!("{name}.json")), "{name}");
        assert_eq!(code, u8::from(failed), "{name}");
    }
}

#[test]
fn every_case_has_the_same_eleven_checks_and_a_fix_for_each_that_is_not_ok() {
    for (name, display) in cases() {
        let data = report(&display).to_json();
        let checks = data["checks"].as_array().unwrap();
        let names: Vec<&str> = checks
            .iter()
            .map(|check| check["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "config",
                "platform",
                "screen reading",
                "acting behind the front window",
                "xwayland",
                "drive input",
                "the person's own input",
                "stop key",
                "window list",
                "screenshots",
                "the agent's own desktop",
            ],
            "{name}"
        );
        for check in checks {
            assert_eq!(
                check["status"] == "ok",
                check["fix"].is_null(),
                "{name}: {check}"
            );
        }
    }
}

#[test]
fn nothing_is_a_problem_where_everything_works_and_each_failure_is_one_problem() {
    let problems = |display: DisplayServer| report(&display).problems();
    assert_eq!(problems(acting(capable())), 0);
    let wrong = [
        ("doctor_linux_xwayland", "xwayland"),
        ("doctor_linux_no_xtest", "drive input"),
        ("doctor_linux_no_xinput", "the person's own input"),
        ("doctor_linux_no_stop_key", "stop key"),
        ("doctor_linux_no_window_manager", "window list"),
    ];
    for (name, line) in wrong {
        let (_, display) = cases().into_iter().find(|(n, _)| *n == name).unwrap();
        let data = report(&display).to_json();
        let found: Vec<&str> = data["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|check| check["status"] == "problem")
            .map(|check| check["name"].as_str().unwrap())
            .collect();
        assert_eq!(found, [line], "{name}");
    }
}

#[test]
fn xwayland_says_that_drive_is_refused_and_that_nothing_is_broken() {
    let text = report(&acting(unprobed(Ok(true)))).to_text();
    assert!(text.contains("drive mode is refused") && text.contains("pure X11 session"));
    assert!(text.contains("Nothing on this computer is broken"));
    for name in ["drive input", "the person's own input", "stop key"] {
        assert!(
            text.contains(&format!("unknown  {name}: not checked")),
            "{name}"
        );
    }
    assert!(!text.contains("so drive mode can post input"));
    assert!(text.contains("1 problem found; 4 checks could not be made"));
    assert_eq!(
        text.matches("reading and background acting go through")
            .count(),
        1
    );
}

#[test]
fn on_a_wayland_desktop_the_window_list_fix_is_not_to_run_a_window_manager() {
    let (_, display) = cases()
        .into_iter()
        .find(|(name, _)| *name == "doctor_linux_xwayland_no_window_list")
        .unwrap();
    let text = report(&display).to_text();
    assert!(text.contains("gives X11 programs no list") && !text.contains("Run a window manager"));
    assert!(text.contains("2 problems found; 4 checks could not be made"));
}

#[test]
fn a_probe_of_xwayland_that_failed_is_unknown_and_holds_back_drive() {
    let (_, display) = cases()
        .into_iter()
        .find(|(name, _)| *name == "doctor_linux_xwayland_unknown")
        .unwrap();
    let data = report(&display).to_json();
    let status = |name: &str| {
        let checks = data["checks"].as_array().unwrap();
        let check = checks.iter().find(|check| check["name"] == name).unwrap();
        check["status"].as_str().unwrap().to_owned()
    };
    assert_eq!(status("xwayland"), "unknown");
    for name in ["drive input", "the person's own input", "stop key"] {
        assert_eq!(status(name), "unknown", "{name}");
    }
    assert_eq!(data["problems"], 0);
}

#[test]
fn an_x_server_that_answered_and_could_not_be_asked_is_not_said_to_be_absent() {
    let (_, display) = cases()
        .into_iter()
        .find(|(name, _)| *name == "doctor_linux_acting_not_asked")
        .unwrap();
    let text = report(&display).to_text();
    assert!(text.contains("could not be asked: no X server took a connection"));
    assert!(!text.contains("no X11 display answered"));
}

#[test]
fn no_at_bridge_is_a_problem_for_the_values_that_switch_gtks_bridge_off() {
    let line = |value: Option<&str>| {
        let display = DisplayServer {
            no_bridge: value.map(str::to_owned),
            ..reading(Ok(true))
        };
        report(&display).to_json()["checks"][2].clone()
    };
    for off in ["1", "01", " 1", "+1", "1x"] {
        let check = line(Some(off));
        assert_eq!(check["status"], "problem", "{off:?}");
        assert!(check["message"].as_str().unwrap().contains("NO_AT_BRIDGE"));
        assert!(
            check["fix"]
                .as_str()
                .unwrap()
                .contains("Unset NO_AT_BRIDGE")
        );
    }
    for on in [
        None,
        Some(""),
        Some("0"),
        Some("2"),
        Some("true"),
        Some("-1"),
        Some("11"),
    ] {
        assert_eq!(line(on)["status"], "ok", "{on:?}");
    }
    let silent = DisplayServer {
        no_bridge: Some("1".to_owned()),
        ..reading(unread(true, true, "late"))
    };
    assert!(!report(&silent).to_text().contains("NO_AT_BRIDGE"));
}

#[test]
fn without_an_x_server_the_checks_of_acting_are_not_made() {
    let data = report(&found(Some((":7", Err("refused"))), false)).to_json();
    assert_eq!(data["problems"], 1);
    assert_eq!(data["unknown"], 8);
}

#[test]
fn the_platform_line_names_the_display_and_claims_nothing_else() {
    let line = |display: &DisplayServer| {
        let text = report(display).to_text();
        text.lines().nth(1).unwrap().to_owned()
    };
    let x11 = line(&found(Some((":99", Ok(()))), false));
    assert!(x11.contains("DISPLAY=:99") && x11.starts_with("ok") && !x11.contains("acts"));
    let wayland = line(&found(None, true));
    assert!(wayland.contains("Wayland") && wayland.contains("needs X11"));
}

#[test]
fn each_state_of_the_bus_says_what_to_do() {
    let fix = |found_of_the_bus: Result<bool, Unread>| {
        let data = report(&reading(found_of_the_bus)).to_json();
        data["checks"][2]["fix"].as_str().unwrap().to_owned()
    };
    assert!(fix(Ok(false)).contains("org.a11y.Status IsEnabled b true"));
    assert!(fix(no_session_bus("gone")).contains("inside your desktop session"));
    assert!(fix(unread(true, false, "")).contains("at-spi2-core"));
    assert!(fix(silent("late")).contains("Log out and in again"));
    // With no session bus, nothing says what is installed.
    assert!(fix(unread(false, false, "gone")).contains("inside your desktop session"));
}

#[test]
fn a_display_name_cannot_forge_a_line() {
    let display = found(
        Some((":0\nok       platform: fine\u{1b}[2J", Ok(()))),
        false,
    );
    // Ten checks, the line under each of the eight that are not ok, the sum.
    assert!(is_clean(&report(&display).to_text(), 20));
}

#[test]
fn the_words_of_a_bus_cannot_forge_a_line() {
    let forged = "gone\nok       screen reading: fine\u{1b}[2J";
    for found_of_the_bus in [no_session_bus(forged), silent(forged)] {
        // Ten checks, the line under the two that are not ok, the sum.
        assert!(is_clean(&report(&reading(found_of_the_bus)).to_text(), 14));
    }
}
