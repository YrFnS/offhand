use crate::doctor::{ConfigFact, Facts, OsFacts, Report, tilde};
use crate::test_desktop::{golden, is_clean, printed};

/// A computer where every check is ok.
fn healthy() -> Facts {
    Facts {
        config: ConfigFact::Defaults,
        stop_key: "esc".to_owned(),
        os: Some(OsFacts {
            screen: Ok(()),
            behind: Some(true),
            watch: Some(Ok(())),
            elevated: Some(false),
        }),
    }
}

fn bad_config() -> Facts {
    Facts {
        config: ConfigFact::Bad("my.toml: safety.stop_presses must be at least 1".to_owned()),
        ..healthy()
    }
}

fn no_platform() -> Facts {
    Facts {
        config: ConfigFact::Loaded("~/.config/offhand/config.toml".to_owned()),
        os: None,
        ..healthy()
    }
}

/// A stop key Windows gives no fixed key code, on an offhand that runs as
/// administrator.
fn unwatched_key() -> Facts {
    let mut facts = healthy();
    facts.stop_key = "ö".to_owned();
    if let Some(os) = &mut facts.os {
        os.watch = Some(Err(
            "the watched key is a named key, a letter or a digit".to_owned()
        ));
        os.elevated = Some(true);
    }
    facts
}

fn cases() -> [(&'static str, Facts); 4] {
    [
        ("doctor_ok", healthy()),
        ("doctor_bad_config", bad_config()),
        ("doctor_no_platform", no_platform()),
        ("doctor_stop_key", unwatched_key()),
    ]
}

#[test]
fn the_text_is_frozen() {
    for (name, facts) in cases() {
        let text = Report::of(&facts).to_text();
        assert_eq!(text, golden(&format!("{name}.txt")), "{name}");
    }
}

#[test]
fn the_json_is_frozen() {
    for (name, facts) in cases() {
        let data = Report::of(&facts).to_json();
        assert_eq!(
            printed("doctor", data),
            golden(&format!("{name}.json")),
            "{name}"
        );
    }
}

#[test]
fn only_a_problem_counts_as_one() {
    let problems = |facts: &Facts| Report::of(facts).problems();
    assert_eq!(problems(&healthy()), 0);
    assert_eq!(problems(&bad_config()), 1);
    assert_eq!(problems(&no_platform()), 1);
    assert_eq!(problems(&unwatched_key()), 1);

    // Nothing says whether offhand is elevated: unknown, and no problem.
    let mut facts = healthy();
    if let Some(os) = &mut facts.os {
        os.elevated = None;
    }
    let report = Report::of(&facts);
    assert_eq!(report.problems(), 0);
    assert_eq!(report.to_json()["unknown"], 1);
    assert!(
        report
            .to_text()
            .ends_with("no problems found; 1 check could not be made\n")
    );
}

#[test]
fn a_silent_accessibility_service_leaves_what_needs_it_unknown() {
    let mut facts = healthy();
    facts.os = Some(OsFacts {
        screen: Err("no answer".to_owned()),
        behind: None,
        watch: None,
        elevated: Some(false),
    });
    let data = Report::of(&facts).to_json();
    let statuses: Vec<&str> = data["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        statuses,
        ["ok", "ok", "problem", "unknown", "unknown", "ok"]
    );
    assert_eq!(data["problems"], 1);
    assert_eq!(data["unknown"], 2);
}

#[test]
fn every_check_that_is_not_ok_says_what_to_do() {
    for (name, facts) in cases() {
        let data = Report::of(&facts).to_json();
        for check in data["checks"].as_array().unwrap() {
            assert_eq!(
                check["status"] == "ok",
                check["fix"].is_null(),
                "{name}: {check}"
            );
        }
    }
}

#[test]
fn a_loader_error_cannot_forge_a_line() {
    let mut facts = healthy();
    facts.config = ConfigFact::Bad("a.toml: bad\nok       platform: fine\u{1b}[2J".to_owned());
    let text = Report::of(&facts).to_text();
    // Six checks, the line under the one problem, and the sum.
    assert!(is_clean(&text, 8), "{text:?}");
}

#[test]
fn the_home_folder_is_shown_as_a_tilde() {
    let home = Some("/home/sam");
    assert_eq!(tilde("/home/sam/c.toml: bad", home), "~/c.toml: bad");
    assert_eq!(tilde("/etc/c.toml", home), "/etc/c.toml");
    // Another account whose name only begins the same way keeps its name.
    assert_eq!(tilde("/home/samuel/c.toml", home), "/home/samuel/c.toml");
    assert_eq!(tilde("/home/samuel /home/sam/c", home), "/home/samuel ~/c");
    assert_eq!(tilde("/etc/c.toml", Some("/")), "/etc/c.toml");
    assert_eq!(tilde("/etc/c.toml", None), "/etc/c.toml");
}
