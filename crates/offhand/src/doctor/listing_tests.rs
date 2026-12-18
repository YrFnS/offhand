use crate::doctor::{ConfigFact, DisplayServer, Report};
use crate::test_desktop::{golden, is_clean, printed};

fn found(x11: Option<(&str, Result<(), &str>)>, wayland: bool) -> DisplayServer {
    let owned = |(named, answers): (&str, Result<(), &str>)| {
        (named.to_owned(), answers.map_err(str::to_owned))
    };
    DisplayServer {
        x11: x11.map(owned),
        wayland,
    }
}

fn cases() -> [(&'static str, DisplayServer); 4] {
    let refused = "I/O error: No such file or directory (os error 2)";
    [
        ("doctor_linux_x11", found(Some((":0", Ok(()))), true)),
        (
            "doctor_linux_refused",
            found(Some((":7", Err(refused))), false),
        ),
        ("doctor_linux_wayland", found(None, true)),
        ("doctor_linux_no_display", found(None, false)),
    ]
}

fn report(display: &DisplayServer) -> Report {
    Report::listing_only(&ConfigFact::Defaults, display)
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
fn listing_alone_is_a_problem_whatever_display_server_is_found() {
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
        assert_eq!(data["problems"], 1, "{name}");
        assert_eq!(data["unknown"], 4, "{name}");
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
fn the_platform_line_names_the_display_and_says_that_only_listing_works() {
    let line = |display: &DisplayServer| {
        let text = report(display).to_text();
        text.lines().nth(1).unwrap().to_owned()
    };
    let x11 = line(&found(Some((":99", Ok(()))), false));
    assert!(x11.contains("DISPLAY=:99") && x11.contains("only lists windows, apps and displays"));
    let wayland = line(&found(None, true));
    assert!(wayland.contains("Wayland") && wayland.contains("needs X11"));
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
