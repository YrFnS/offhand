use crate::doctor::listing::Unread;
use crate::doctor::{ConfigFact, DisplayServer, Report};
use crate::test_desktop::{golden, is_clean, printed};

fn found(x11: Option<(&str, Result<(), &str>)>, wayland: bool) -> DisplayServer {
    let owned = |(named, answers): (&str, Result<(), &str>)| {
        (named.to_owned(), answers.map_err(str::to_owned))
    };
    DisplayServer {
        x11: x11.map(owned),
        wayland,
        reading: None,
    }
}

/// An X server that answers, and what was found of the accessibility bus.
fn reading(found_of_the_bus: Result<bool, Unread>) -> DisplayServer {
    DisplayServer {
        reading: Some(found_of_the_bus),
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

fn cases() -> [(&'static str, DisplayServer); 8] {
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
    ]
}

fn report(display: &DisplayServer) -> Report {
    Report::not_acting(&ConfigFact::Defaults, display)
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
fn not_acting_is_a_problem_whatever_display_server_and_bus_are_found() {
    for (name, display) in cases() {
        let data = report(&display).to_json();
        let checks = data["checks"].as_array().unwrap();
        let names: Vec<&str> = checks
            .iter()
            .map(|check| check["name"].as_str().unwrap())
            .collect();
        // The same six checks as on an OS where offhand does everything.
        assert_eq!(
            names,
            [
                "config",
                "platform",
                "screen reading",
                "acting behind the front window",
                "stop key",
                "administrator windows",
            ],
            "{name}"
        );
        assert_eq!(checks[1]["status"], "problem", "{name}");
        // The bus is asked only where an X server answers, and is then ok
        // or a problem. The three checks of acting are never made.
        let (screen, problems, unknown) = match &display.reading {
            None => ("unknown", 1, 4),
            Some(Ok(true)) => ("ok", 1, 3),
            Some(Ok(false) | Err(_)) => ("problem", 2, 3),
        };
        assert_eq!(checks[2]["status"], screen, "{name}");
        assert_eq!(data["problems"], problems, "{name}");
        assert_eq!(data["unknown"], unknown, "{name}");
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
fn the_platform_line_names_the_display_and_says_that_offhand_acts() {
    let line = |display: &DisplayServer| {
        let text = report(display).to_text();
        text.lines().nth(1).unwrap().to_owned()
    };
    let x11 = line(&found(Some((":99", Ok(()))), false));
    assert!(
        x11.contains("DISPLAY=:99")
            && x11.contains("acts on its elements")
            && !x11.contains("cannot act")
    );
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
    // Six checks, the line under each of the five that are not ok, the sum.
    assert!(is_clean(&report(&display).to_text(), 12));
}

#[test]
fn the_words_of_a_bus_cannot_forge_a_line() {
    let forged = "gone\nok       screen reading: fine\u{1b}[2J";
    for found_of_the_bus in [no_session_bus(forged), silent(forged)] {
        // Six checks, the line under each of the five that are not ok, the sum.
        assert!(is_clean(&report(&reading(found_of_the_bus)).to_text(), 12));
    }
}
