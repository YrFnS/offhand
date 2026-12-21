use super::open::{OpenTarget, pick, pick_told};
use crate::error::ErrorCode;

fn kind(what: &str) -> OpenTarget {
    OpenTarget::of(what).unwrap_or_else(|error| panic!("{what:?}: {error}"))
}

fn refused(what: &str) -> ErrorCode {
    match OpenTarget::of(what) {
        Ok(target) => panic!("{what:?} is taken for {target:?}"),
        Err(error) => error.code,
    }
}

#[test]
fn a_scheme_a_colon_and_more_is_an_address() {
    for what in [
        "https://example.com/a?b=c#d",
        "HTTP://example.com",
        "mailto:a@b.c",
        "ms-settings:display",
    ] {
        assert_eq!(kind(what), OpenTarget::Address(what.to_owned()), "{what}");
    }
}

#[test]
fn a_drive_letter_or_a_separator_is_a_folder() {
    for what in [
        r"C:\Users",
        "c:/Users",
        "C:",
        r"\\server\share",
        "/home/sam",
        r"docs\notes",
        "./here",
    ] {
        assert_eq!(kind(what), OpenTarget::Folder(what.to_owned()), "{what}");
    }
}

#[test]
fn any_other_text_is_an_app_name_without_the_spaces_around_it() {
    for (what, name) in [
        ("Notepad", "Notepad"),
        ("  Visual Studio Code ", "Visual Studio Code"),
        ("Notepad++", "Notepad++"),
        ("Paint.NET", "Paint.NET"),
        ("متصفح", "متصفح"),
        // Nothing is expanded.
        ("%USERPROFILE%", "%USERPROFILE%"),
        ("~", "~"),
        ("Halo : Reach", "Halo : Reach"),
    ] {
        assert_eq!(kind(what), OpenTarget::App(name.to_owned()), "{what}");
    }
}

#[test]
fn an_address_that_could_carry_more_than_itself_is_not_one() {
    for what in [
        "https://example.com/a b",
        "https://example.com/\" --flag",
        "https://example.com/\r\nx",
        "https:",
    ] {
        assert_eq!(refused(what), ErrorCode::InvalidCommand, "{what:?}");
    }
    for what in ["", "   "] {
        assert_eq!(refused(what), ErrorCode::InvalidCommand, "{what:?}");
    }
}

#[test]
fn a_file_address_is_a_file_by_its_path_and_is_not_opened() {
    for what in ["file:///C:/tools/run.exe", "FILE:C:/a.txt", "file:"] {
        assert_eq!(refused(what), ErrorCode::Unsupported, "{what}");
    }
}

#[test]
fn a_shell_address_names_a_thing_on_this_computer_and_is_not_opened() {
    for what in [
        r"shell:AppsFolder\x",
        "SHELL:startup",
        "Shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        "shell:",
    ] {
        let error = OpenTarget::of(what).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported, "{what}");
        assert!(error.message.contains("by its name"), "{}", error.message);
    }
}

const APPS: [&str; 5] = ["Paint", "Notepad", "Notepad++", "Excel", "excel"];

#[test]
fn the_whole_name_picks_the_app_whatever_its_case() {
    assert_eq!(pick(&APPS, "Notepad", 10), Ok(1));
    assert_eq!(pick(&APPS, " nOTEPAD ", 10), Ok(1));
    assert_eq!(pick(&APPS, "notepad++", 10), Ok(2));
    assert_eq!(pick(&["ÉCOLE"], "école", 10), Ok(0));
}

#[test]
fn a_part_of_a_name_picks_nothing_and_lists_the_names_that_hold_it() {
    let error = pick(&APPS, "note", 10).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidCommand);
    assert!(
        error.message.ends_with(r#""Notepad", "Notepad++""#),
        "{}",
        error.message
    );
    // Even when one name alone holds it.
    let error = pick(&APPS, "pain", 10).unwrap_err();
    assert!(error.message.ends_with(r#": "Paint""#), "{}", error.message);
}

#[test]
fn a_name_two_apps_share_picks_nothing() {
    let error = pick(&APPS, "Excel", 10).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidCommand);
    assert!(
        error.message.starts_with("2 apps are called `Excel`"),
        "{}",
        error.message
    );
    assert!(
        error.message.ends_with(r#""Excel", "excel""#),
        "{}",
        error.message
    );
}

#[test]
fn a_name_no_app_has_lists_nothing() {
    let error = pick(&APPS, "Solitaire", 10).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidCommand);
    assert!(!APPS.iter().any(|app| error.message.contains(app)));
    assert_eq!(
        pick::<&str>(&[], "Paint", 10).unwrap_err().code,
        ErrorCode::InvalidCommand
    );
}

#[test]
fn an_error_lists_as_many_names_as_it_may_and_none_that_could_rewrite_a_line() {
    let names: Vec<String> = (1..=25).map(|n| format!("Tool {n:02}")).collect();
    let error = pick(&names, "tool", 10).unwrap_err();
    assert!(error.message.contains("Tool 10"), "{}", error.message);
    assert!(!error.message.contains("Tool 11"), "{}", error.message);
    assert!(error.message.ends_with("and 15 more"), "{}", error.message);
    let error = pick(&names, "tool", 3).unwrap_err();
    assert!(
        error
            .message
            .ends_with(r#"25 apps: "Tool 01", "Tool 02", "Tool 03", and 22 more"#),
        "{}",
        error.message
    );
    let error = pick(&names, "tool", 25).unwrap_err();
    assert!(
        error.message.ends_with(r#""Tool 24", "Tool 25""#),
        "{}",
        error.message
    );

    for wanted in ["tool", "tool\u{1b}[2J"] {
        let error = pick(&["Evil\r\u{202e}Tool"], wanted, 10).unwrap_err();
        assert!(
            !error.message.contains(crate::text::is_unprintable),
            "{:?}",
            error.message
        );
    }
}

#[test]
fn a_listed_name_is_in_quotes_so_one_name_cannot_read_as_two() {
    let names = ["Paint, Notepad", r#"Paint "3D", Pro"#, "Notepad"];
    let error = pick(&names, "pain", 10).unwrap_err();
    assert!(
        error
            .message
            .ends_with(r#"2 apps: "Paint, Notepad", "Paint \"3D\", Pro""#),
        "{}",
        error.message
    );
    let error = pick(&["A, B", "a, b"], "A, B", 10).unwrap_err();
    assert!(
        error.message.ends_with(r#"opened: "A, B", "a, b""#),
        "{}",
        error.message
    );
}

#[test]
fn an_error_that_may_list_no_name_says_only_how_many_there_are() {
    let error = pick(&APPS, "note", 0).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidCommand);
    assert!(
        error
            .message
            .ends_with("That text is in the names of 2 apps"),
        "{}",
        error.message
    );
    let error = pick(&APPS, "pain", 0).unwrap_err();
    assert!(
        error.message.ends_with("the name of 1 app"),
        "{}",
        error.message
    );
    let error = pick(&APPS, "Excel", 0).unwrap_err();
    assert_eq!(
        error.message,
        "2 apps are called `Excel`, so nothing was opened"
    );
    // The name that picks one app still picks it.
    assert_eq!(pick(&APPS, "paint", 0), Ok(0));
}

#[test]
fn a_platform_that_takes_more_than_a_name_says_so_in_the_same_answer() {
    let plain = pick(&APPS, "winver", 10).unwrap_err();
    assert_eq!(
        plain.message,
        "no app is called `winver`, so nothing was opened; `open` takes an app's whole name. \
         That text is in no app's name"
    );
    let told = pick_told(&APPS, "pain", 10, "a name, or a file name").unwrap_err();
    assert_eq!(told.code, plain.code);
    assert_eq!(
        told.message,
        "no app is called `pain`, so nothing was opened; `open` takes a name, or a file name. \
         That text is in the name of 1 app: \"Paint\""
    );
    // It picks as `pick` does, and says of a shared name what `pick` says.
    assert_eq!(pick_told(&APPS, " nOTEPAD ", 10, "x"), Ok(1));
    let shared = |takes| pick_told(&APPS, "Excel", 10, takes).unwrap_err();
    assert_eq!(shared("x"), pick(&APPS, "Excel", 10).unwrap_err());
}
