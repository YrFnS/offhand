use offhand_core::config::Limits;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::FakePlatform;
use serde_json::json;

use crate::test_desktop::{desktop, golden, hostile_desktop, is_clean, printed};
use crate::windows::run;

#[test]
fn lists_the_windows_as_text() {
    let (text, _) = run(&Limits::default(), &mut desktop()).unwrap();
    assert_eq!(text, golden("windows.txt"));
}

#[test]
fn lists_the_windows_as_json() {
    let (_, data) = run(&Limits::default(), &mut desktop()).unwrap();
    assert_eq!(printed("windows", data), golden("windows.json"));
}

#[test]
fn an_app_name_or_title_cannot_forge_a_line() {
    let (text, _) = run(&Limits::default(), &mut hostile_desktop()).unwrap();
    assert!(is_clean(&text, 1), "{text:?}");
    assert!(text.starts_with("104 \"a\\\" focused\\n105 \\\"b\" \"t\\r\\n#9 "));
}

#[test]
fn names_and_titles_are_cut_to_the_configured_length() {
    let limits = Limits {
        snapshot_text_chars: 5,
        ..Limits::default()
    };
    let (text, data) = run(&limits, &mut desktop()).unwrap();
    assert_eq!(text.lines().next(), Some("101 \"notep…\" \"notes…\""));
    assert_eq!(data["windows"][0]["title"], "notes…");
}

#[test]
fn no_windows_is_an_empty_list() {
    let (text, data) = run(&Limits::default(), &mut FakePlatform::new()).unwrap();
    assert_eq!(text, "");
    assert_eq!(data, json!({ "windows": [] }));
}

#[test]
fn a_platform_failure_keeps_its_code() {
    let mut platform = desktop();
    platform.fail_next(Error::new(ErrorCode::PermissionMissing, "no access"));
    let error = run(&Limits::default(), &mut platform).unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);
}
