use offhand_core::config::Limits;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::FakePlatform;
use serde_json::Value;

use crate::args::{Cli, parse};
use crate::observe::run;
use crate::test_desktop::{
    MAIL_TITLE, bare, desktop, golden, hostile_desktop, is_clean, printed, window,
};

/// Runs `offhand observe` with `options` against `platform`.
fn observe_on(
    platform: &mut FakePlatform,
    limits: &Limits,
    options: &[&str],
) -> Result<(String, Value), Error> {
    let line = ["observe"].iter().chain(options);
    let Cli::Observe(args) = parse(line.map(|arg| (*arg).to_owned())).unwrap() else {
        panic!("expected observe");
    };
    run(&args, limits, platform)
}

fn observe(options: &[&str]) -> Result<(String, Value), Error> {
    observe_on(&mut desktop(), &Limits::default(), options)
}

/// The handle of the window that `options` choose.
fn chosen(options: &[&str]) -> u64 {
    let (_, data) = observe(options).unwrap();
    data["window"]["handle"].as_u64().unwrap()
}

/// The message of the `invalid_args` error that `options` end in.
fn refusal(options: &[&str]) -> String {
    let error = observe(options).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs, "{options:?}");
    error.message
}

/// The ids of the elements that `options` print.
fn ids(options: &[&str]) -> Vec<u64> {
    let (text, data) = observe(options).unwrap();
    let elements = data["snapshot"]["elements"].as_array().unwrap();
    // The text form prints the same elements, after the mark's line and
    // the window's.
    assert_eq!(text.lines().count(), elements.len() + 2, "{options:?}");
    elements
        .iter()
        .map(|element| element["id"].as_u64().unwrap())
        .collect()
}

#[test]
fn prints_the_window_and_its_elements_as_text() {
    let (text, _) = observe(&[]).unwrap();
    // The MCP tool `observe` prints the same file under its own first line.
    let expected = format!("snapshot e1050e61a767bad3\n{}", golden("observe.txt"));
    assert_eq!(text, expected);
}

#[test]
fn prints_the_window_and_its_elements_as_json() {
    let (_, data) = observe(&[]).unwrap();
    assert_eq!(printed("observe", data), golden("observe.json"));
}

#[test]
fn with_no_choice_it_reads_the_window_that_has_the_keyboard() {
    assert_eq!(chosen(&[]), 103);

    let mut none = desktop();
    none.set_window(window(103, "mail", MAIL_TITLE), bare(MAIL_TITLE));
    let error = observe_on(&mut none, &Limits::default(), &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.message.starts_with("no window has the keyboard"));

    let mut two = desktop();
    let mut second = window(101, "notepad", "notes.txt - Notepad");
    second.focused = true;
    two.set_window(second, bare("notes.txt - Notepad"));
    let error = observe_on(&mut two, &Limits::default(), &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    // The fake lists a window that was scripted again last.
    assert_eq!(
        error.message,
        "more than one window has the keyboard: 103, 101; choose one with --window"
    );
}

#[test]
fn window_chooses_by_handle() {
    let (text, _) = observe(&["--window", "101"]).unwrap();
    assert_eq!(
        text,
        "snapshot 1fa1daad24077454\nwindow 101 \"notepad\" \"notes.txt - Notepad\"\n#1 window \"notes.txt - Notepad\"\n"
    );
    assert!(refusal(&["--window", "999"]).starts_with("no window has the handle 999"));
}

#[test]
fn app_chooses_by_the_whole_name_in_any_case() {
    assert_eq!(chosen(&["--app", "MAIL"]), 103);
    assert!(refusal(&["--app", "paint"]).starts_with("no window belongs to the app `paint`"));
    assert!(refusal(&["--app", "note"]).starts_with("no window"));
    let two = refusal(&["--app", "notepad"]);
    assert_eq!(
        two,
        "more than one window belongs to the app `notepad`: 101, 102; choose one with --window"
    );
}

#[test]
fn title_chooses_by_a_part_of_the_title_in_any_case() {
    assert_eq!(chosen(&["--title", "INBOX"]), 103);
    assert_eq!(chosen(&["--title", "todo"]), 102);
    assert!(refusal(&["--title", "paint"]).starts_with("no window has `paint` in its title"));
    let two = refusal(&["--title", "notepad"]);
    assert_eq!(
        two,
        "more than one window has `notepad` in its title: 101, 102; choose one with --window"
    );
}

#[test]
fn each_filter_reaches_the_view() {
    assert_eq!(ids(&[]), [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(ids(&["--interactive"]), [2, 3, 4, 5, 6, 7]);
    assert_eq!(ids(&["--within", "#5"]), [5, 6, 7]);
    assert_eq!(ids(&["--within", "5"]), [5, 6, 7]);
    assert_eq!(ids(&["--text", "ANA"]), [7]);
    assert_eq!(ids(&["--role", "button"]), [2, 3]);
}

#[test]
fn the_filters_combine() {
    let all = [
        "--interactive",
        "--within",
        "#5",
        "--role",
        "listitem",
        "--text",
        "invoice",
    ];
    assert_eq!(ids(&all), [6]);
    assert!(ids(&["--role", "button", "--text", "invoice"]).is_empty());
}

#[test]
fn within_an_element_the_window_lacks_is_refused() {
    assert_eq!(
        refusal(&["--within", "#99"]),
        "the snapshot has no element #99"
    );
}

#[test]
fn the_limits_come_from_the_config() {
    let limits = Limits {
        snapshot_elements: 2,
        snapshot_text_chars: 5,
        ..Limits::default()
    };
    let (text, data) = observe_on(&mut desktop(), &limits, &[]).unwrap();
    assert_eq!(
        text,
        "snapshot e1050e61a767bad3\nwindow 103 \"mail\" \"Inbox…\" focused\n#1 window \"Inbox…\"\n #2 button \"Send\" click focus\ncut after #2: 2 of 8 elements\n"
    );
    assert_eq!(data["window"]["title"], "Inbox…");
    assert_eq!(data["snapshot"]["cut_after"], 2);
}

#[test]
fn a_title_or_app_name_cannot_forge_a_line() {
    let (text, _) = observe_on(&mut hostile_desktop(), &Limits::default(), &[]).unwrap();
    // The mark, the header and the window's own element, and nothing the
    // title made up.
    assert!(is_clean(&text, 3), "{text:?}");
    let (_, text) = text.split_once('\n').unwrap();
    assert!(text.starts_with("window 104 \"a\\\" focused\\n105 \\\"b\" \"t\\r\\n#9 "));
}

#[test]
fn a_platform_failure_keeps_its_code() {
    let mut platform = desktop();
    platform.fail_next(Error::new(ErrorCode::PermissionMissing, "no access"));
    let error = observe_on(&mut platform, &Limits::default(), &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);
}
