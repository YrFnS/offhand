use offhand_core::config::{Config, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{CaptureTarget, ElementHandle, RawElement, WindowHandle};
use serde_json::{Value, json};

use crate::args::{Cli, parse};
use crate::observe::{Observed, run};
use crate::screenshot_tests::{Out, capped, pictured};
use crate::test_desktop::{
    MAIL_TITLE, bare, desktop, golden, hostile_desktop, is_clean, place_mail, printed, window,
};

/// Runs `offhand observe` with `options` against `platform`.
fn seen_on(
    platform: &mut FakePlatform,
    config: &Config,
    options: &[&str],
) -> Result<Observed, Error> {
    let line = ["observe"].iter().chain(options);
    let Cli::Observe(args) = parse(line.map(|arg| (*arg).to_owned())).unwrap() else {
        panic!("expected observe");
    };
    run(&args, config, platform)
}

/// What `seen_on` prints, under `limits`.
fn observe_on(
    platform: &mut FakePlatform,
    limits: &Limits,
    options: &[&str],
) -> Result<(String, Value), Error> {
    let config = Config {
        limits: limits.clone(),
        ..Config::default()
    };
    seen_on(platform, &config, options).map(|seen| (seen.text, seen.data))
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

#[test]
fn screenshot_writes_the_picture_and_prints_where_its_pixels_are() {
    let out = Out::new("observe");
    let file = out.0.display().to_string();
    let mut platform = pictured();
    let options = ["--role", "button", "--screenshot", &file];
    let seen = seen_on(&mut platform, &capped(400), &options).unwrap();
    assert!(!seen.no_picture);
    assert_eq!(seen.exit_code(), 0);
    // The snapshot as without the option, then the lines `offhand
    // screenshot` prints under its window.
    let (snapshot, data) = observe(&["--role", "button"]).unwrap();
    let alone = golden("screenshot.txt");
    let (_, picture) = alone.split_once('\n').unwrap();
    assert_eq!(seen.text, format!("{snapshot}{picture}"));
    assert_eq!(seen.text, golden("observe_screenshot.txt"));
    assert_eq!(
        printed("observe", seen.data.clone()),
        golden("observe_screenshot.json")
    );
    // The JSON is the snapshot's and the picture's fields, side by side.
    let mut both = data;
    for name in ["image", "captured", "scaled_down", "screen", "scale"] {
        assert_ne!(seen.data[name], Value::Null, "{name}");
        both[name] = seen.data[name].clone();
    }
    assert_eq!(seen.data, both);
    // The longest side is the setting `screenshot.side_pixels`.
    assert_eq!(out.size(), Some((400, 300)));
    assert_eq!(
        platform.captured(),
        [CaptureTarget::Window(WindowHandle(103))]
    );
}

#[test]
fn an_open_menu_is_named_and_can_be_read_alone() {
    let mut platform = desktop();
    let mut menu = RawElement::new(ElementHandle(90), Role::Menu, "Move to");
    let archive = RawElement::new(ElementHandle(91), Role::MenuItem, "Archive");
    menu.children = vec![archive];
    platform.set_owned(WindowHandle(103), window(104, "mail", ""), menu);
    let config = Config::default();
    let seen = seen_on(&mut platform, &config, &["--role", "button"]).unwrap();
    // Named also where the list leaves it out.
    let open = "open in it: menu \"Move to\" #1-#2";
    assert_eq!(seen.text.lines().nth(2), Some(open));
    let alone = seen_on(&mut platform, &config, &["--surfaces"]).unwrap();
    let lines: Vec<&str> = alone.text.lines().skip(2).collect();
    let menu = [
        "menu in front of the window:",
        "#1 menu \"Move to\"",
        " #2 menuitem \"Archive\"",
    ];
    assert_eq!(lines, [&[open][..], &menu].concat());
    let first = json!({ "kind": "menu", "name": "Move to", "first": 1, "last": 2 });
    assert_eq!(alone.data["surfaces"], json!([first]));

    let (text, data) = observe(&["--surfaces"]).unwrap();
    let none = "open in it: no menu, dialog or popover";
    assert_eq!(text.lines().skip(2).collect::<Vec<_>>(), [none]);
    assert_eq!(data["surfaces"], json!([]));
    // With neither, nothing is said, as before.
    assert_eq!(observe(&[]).unwrap().1.get("surfaces"), None);
}

#[test]
fn numbers_are_drawn_on_the_picture_and_counted() {
    let (plain, numbered) = (Out::new("plain"), Out::new("numbered"));
    let seen = |out: &Out, more: &[&str]| {
        let file = out.0.display().to_string();
        let options = [&["--role", "button", "--screenshot", &file], more].concat();
        let mut platform = pictured();
        place_mail(&mut platform, (-1280, 0));
        seen_on(&mut platform, &capped(400), &options).unwrap()
    };
    let without = seen(&plain, &[]);
    let with = seen(&numbered, &["--numbers"]);
    let said = "the numbers of 2 elements are drawn on it\n";
    assert_eq!(with.text, format!("{}{said}", without.text));
    assert_eq!(with.data["numbers"], 2);
    assert_eq!(without.data["numbers"], Value::Null);
    // The same size, so a pixel of it is the same place.
    assert_eq!(plain.size(), numbered.size());
    assert_ne!(
        std::fs::read(&plain.0).unwrap(),
        std::fs::read(&numbered.0).unwrap()
    );
    let error = parse(["observe", "--numbers"].map(str::to_owned).into_iter()).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.message.contains("--screenshot <file.png>"), "{error}");
}

#[test]
fn without_screenshot_nothing_is_captured() {
    let mut platform = pictured();
    let seen = seen_on(&mut platform, &Config::default(), &[]).unwrap();
    assert!(!seen.no_picture);
    assert_eq!(seen.exit_code(), 0);
    assert!(platform.captured().is_empty());
    assert_eq!(printed("observe", seen.data), golden("observe.json"));
}

#[test]
fn a_picture_that_cannot_be_taken_keeps_the_snapshot() {
    let out = Out::new("observe-refused");
    let file = out.0.display().to_string();
    // The fake has no picture of this window, as of a minimised one.
    let options = ["--window", "101", "--screenshot", &file];
    let seen = seen_on(&mut pictured(), &Config::default(), &options).unwrap();
    assert!(seen.no_picture);
    // The command ends with 1, though the snapshot is printed.
    assert_eq!(seen.exit_code(), 1);
    let (snapshot, mut data) = observe(&["--window", "101"]).unwrap();
    let said = "the window 101 shows no picture";
    assert_eq!(
        seen.text,
        format!("{snapshot}no picture: unsupported: {said}\n")
    );
    data["no_picture"] = json!({ "code": "unsupported", "message": said });
    assert_eq!(seen.data, data);
    assert_eq!(seen.text, golden("observe_no_picture.txt"));
    // Its JSON is not `ok`, as the code says, and holds the snapshot.
    let good = seen.exit_code() == 0;
    let (json, code) = crate::test_desktop::printed_as("observe", seen.data, good);
    assert_eq!((json, code), (golden("observe_no_picture.json"), 1));
    assert_eq!(out.size(), None);
}

#[test]
fn a_picture_file_that_cannot_be_written_keeps_the_snapshot() {
    let folder = Out::new("observe-absent-folder");
    let file = folder.0.join("picture.png").display().to_string();
    let seen = seen_on(
        &mut pictured(),
        &Config::default(),
        &["--screenshot", &file],
    )
    .unwrap();
    assert!(seen.no_picture);
    assert_eq!(seen.exit_code(), 1);
    assert_eq!(seen.data["no_picture"]["code"], "io");
    assert_eq!(seen.data["snapshot"]["total"], 8);
    let last = seen.text.lines().last().unwrap();
    assert!(last.starts_with("no picture: io: "), "{last}");
    assert!(last.contains("picture.png"), "{last}");
}

#[test]
fn a_window_that_cannot_be_read_gets_no_picture() {
    let out = Out::new("observe-no-window");
    let file = out.0.display().to_string();
    let mut platform = pictured();
    let options = ["--app", "notepad", "--screenshot", &file];
    let error = seen_on(&mut platform, &Config::default(), &options)
        .err()
        .unwrap();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(platform.captured().is_empty());
    assert_eq!(out.size(), None);
}

#[test]
fn screenshot_names_the_file_of_the_picture() {
    let parsed = |options: &[&str]| {
        let line = ["observe"].iter().chain(options);
        parse(line.map(|arg| (*arg).to_owned()))
    };
    let Cli::Observe(args) = parsed(&["--screenshot", "w.png", "--json"]).unwrap() else {
        panic!("expected observe");
    };
    assert_eq!(args.screenshot, Some("w.png".into()));
    let error = parsed(&["--screenshot"]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(error.message, "--screenshot needs a value");
}
