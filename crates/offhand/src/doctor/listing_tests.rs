use crate::doctor::listing::Unread;
use crate::doctor::{Acting, ConfigFact, DisplayServer, Report};
use crate::test_desktop::{golden, is_clean, printed};

fn found(x11: Option<(&str, Result<(), &str>)>, wayland: bool) -> DisplayServer {
    let owned = |(named, answers): (&str, Result<(), &str>)| {
        (named.to_owned(), answers.map_err(str::to_owned))
    };
    DisplayServer {
        x11: x11.map(owned),
        wayland,
        reading: None,
        acting: None,
    }
}

/// An X server that can do everything acting needs.
fn capable() -> Acting {
    Acting {
        xwayland: false,
        xtest: Ok(()),
        xinput: Some(Ok(())),
        stop_key: Some(Ok(())),
        windows: Ok(()),
    }
}

/// A working X server and bus, with `acting` found of the server.
fn acting(acting: Acting) -> DisplayServer {
    DisplayServer {
        acting: Some(acting),
        ..reading(Ok(true))
    }
}

/// An X server that answers, and what was found of the accessibility bus.
fn reading(found_of_the_bus: Result<bool, Unread>) -> DisplayServer {
    DisplayServer {
        reading: Some(found_of_the_bus),
        acting: Some(capable()),
        ..found(Some((":0", Ok(()))), true)
    }
}

fn unread(session_bus: bool, installed: bool, error: &str) -> Result<bool, Unread> {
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

fn cases() -> [(&'static str, DisplayServer); 14] {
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
        (
            "doctor_linux_xwayland",
            acting(Acting {
                xwayland: true,
                xinput: None,
                stop_key: None,
                ..capable()
            }),
        ),
        (
            "doctor_linux_xwayland_no_window_list",
            acting(Acting {
                xwayland: true,
                xinput: None,
                stop_key: None,
                windows: Err("this desktop publishes no window list".to_owned()),
                ..capable()
            }),
        ),
        (
            "doctor_linux_no_xtest",
            acting(Acting {
                xtest: Err("this X server has no XTEST extension".to_owned()),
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
                ..capable()
            }),
        ),
    ]
}

fn report(display: &DisplayServer) -> Report {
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
        let data = report(&display).to_json();
        assert_eq!(
            printed("doctor", data),
            golden(&format!("{name}.json")),
            "{name}"
        );
    }
}

#[test]
fn every_case_has_the_same_nine_checks_and_a_fix_for_each_that_is_not_ok() {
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
    let text = report(&acting(Acting {
        xwayland: true,
        xinput: None,
        stop_key: None,
        ..capable()
    }))
    .to_text();
    assert!(text.contains("drive mode is refused") && text.contains("pure X11 session"));
    assert!(text.contains("Nothing on this computer is broken"));
    // The two watches are not tried there, and that is not a problem.
    assert!(text.contains("unknown  stop key"));
    assert!(text.contains("1 problem found; 2 checks could not be made"));
}

#[test]
fn on_a_wayland_desktop_the_window_list_fix_is_not_to_run_a_window_manager() {
    let (_, display) = cases()
        .into_iter()
        .find(|(name, _)| *name == "doctor_linux_xwayland_no_window_list")
        .unwrap();
    let text = report(&display).to_text();
    assert!(text.contains("gives X11 programs no list") && !text.contains("Run a window manager"));
    assert!(text.contains("2 problems found; 2 checks could not be made"));
}

#[test]
fn without_an_x_server_the_checks_of_acting_are_not_made() {
    let data = report(&found(Some((":7", Err("refused"))), false)).to_json();
    assert_eq!(data["problems"], 1);
    assert_eq!(data["unknown"], 7);
}

#[test]
fn the_platform_line_names_the_display_and_says_that_offhand_acts() {
    let line = |display: &DisplayServer| {
        let text = report(display).to_text();
        text.lines().nth(1).unwrap().to_owned()
    };
    let x11 = line(&found(Some((":99", Ok(()))), false));
    assert!(x11.contains("DISPLAY=:99") && x11.contains("acts on it") && x11.starts_with("ok"));
    let wayland = line(&found(None, true));
    assert!(wayland.contains("Wayland") && wayland.contains("needs X11"));
}

#[test]
fn each_state_of_the_bus_says_what_to_do() {
    let fix = |found_of_the_bus: Result<bool, Unread>| {
        let data = report(&reading(found_of_the_bus)).to_json();
        data["checks"][2]["fix"].as_str().unwrap().to_owned()
    };
    assert!(fix(Ok(false)).contains("toolkit-accessibility true"));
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
    // Nine checks, the line under each of the seven that are not ok, the sum.
    assert!(is_clean(&report(&display).to_text(), 17));
}

#[test]
fn the_words_of_a_bus_cannot_forge_a_line() {
    let forged = "gone\nok       screen reading: fine\u{1b}[2J";
    for found_of_the_bus in [no_session_bus(forged), silent(forged)] {
        // Nine checks, the line under the two that are not ok, the sum.
        assert!(is_clean(&report(&reading(found_of_the_bus)).to_text(), 12));
    }
}
