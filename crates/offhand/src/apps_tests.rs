use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::App;
use offhand_core::platform::fake::FakePlatform;
use serde_json::json;

use crate::apps::run;
use crate::args::Pick;
use crate::observe::{Advice, choose};
use crate::test_desktop::{golden, is_clean, printed, window};

fn app(name: &str, pid: u32, windows: usize) -> App {
    App {
        name: name.to_owned(),
        pid,
        windows,
    }
}

fn listing(apps: Vec<App>) -> FakePlatform {
    let mut platform = FakePlatform::new();
    platform.set_apps(apps);
    platform
}

/// Three apps: one with two windows, one with one, and one whose program
/// the OS will not name.
fn desktop() -> FakePlatform {
    listing(vec![
        app("notepad", 4242, 2),
        app("mail", 977, 1),
        app("", 4, 1),
    ])
}

#[test]
fn lists_the_apps_as_text() {
    let (text, _) = run(&mut desktop()).unwrap();
    assert_eq!(text, golden("apps.txt"));
}

#[test]
fn lists_the_apps_as_json() {
    let (_, data) = run(&mut desktop()).unwrap();
    assert_eq!(printed("apps", data), golden("apps.json"));
}

#[test]
fn an_app_name_cannot_forge_a_line() {
    let name = "a\" pid 1 windows 9\n\"b\u{1b}[2J\u{202e}\u{200b}";
    let (text, data) = run(&mut listing(vec![app(name, 5, 1)])).unwrap();
    assert!(is_clean(&text, 1), "{text:?}");
    assert_eq!(
        text,
        "\"a\\\" pid 1 windows 9\\n\\\"b\\u{1b}[2J\\u{202e}\\u{200b}\" pid 5 windows 1\n"
    );
    // The JSON form holds the name as it is.
    assert_eq!(data["apps"][0]["name"], name);
}

#[test]
fn a_long_name_is_printed_whole_so_that_app_takes_it() {
    let name = "n".repeat(300);
    let (text, data) = run(&mut listing(vec![app(&name, 5, 1)])).unwrap();
    assert_eq!(text, format!("\"{name}\" pid 5 windows 1\n"));

    // What `observe --app` does with the printed name.
    let printed = data["apps"][0]["name"].as_str().unwrap().to_uppercase();
    let windows = vec![window(101, "other", "a"), window(102, &name, "b")];
    let advice = Advice {
        none: "",
        several: "",
    };
    let chosen = choose(&Pick::App(printed), windows, &advice).unwrap();
    assert_eq!(chosen.handle.0, 102);
}

#[test]
fn no_apps_is_an_empty_list() {
    let (text, data) = run(&mut FakePlatform::new()).unwrap();
    assert_eq!(text, "");
    assert_eq!(data, json!({ "apps": [] }));
}

#[test]
fn a_platform_failure_keeps_its_code() {
    let mut platform = desktop();
    platform.fail_next(Error::new(ErrorCode::PermissionMissing, "no access"));
    let error = run(&mut platform).unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);
}
