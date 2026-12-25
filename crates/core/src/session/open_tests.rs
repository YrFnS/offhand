//! `open`: judged by the gate as every line is, then opened by the
//! platform in drive mode and in no other.

use super::fixtures::{self, MODES, SCROLL, WINDOW, batch, stop_code};
use super::{BatchResult, Screen, Session};
use crate::actions::Command;
use crate::config::{Actions, Limits};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::open_address_tests::{self as table, Read};
use crate::platform::{Answer, OpenTarget};
use crate::safety::RiskRules;

/// A machine with three apps and one folder, and no window at all: `open`
/// needs none.
fn machine() -> FakePlatform {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Notepad", "Notepad++", "Character Map"]);
    fake.set_folders(&[r"C:\Users\Sam"]);
    fake
}

/// Runs `line` before any `observe`, in a session that lets `https`
/// addresses open unasked.
fn run(mode: Mode, fake: &mut FakePlatform, line: &str) -> BatchResult {
    run_within(Limits::default(), mode, fake, line)
}

/// The same, in a session with the limits `limits`.
fn run_within(limits: Limits, mode: Mode, fake: &mut FakePlatform, line: &str) -> BatchResult {
    let rules = RiskRules::new(&[], &[], &["https".to_owned()]).unwrap();
    let actions = Actions {
        scroll_amount: SCROLL,
    };
    let mut session = Session::new(WINDOW, mode, rules, limits, actions);
    session.run(fake, 0, &batch(line)).unwrap()
}

/// What `line` opened in drive mode, where it must run.
fn opened(line: &str) -> Vec<OpenTarget> {
    let mut fake = machine();
    let result = run(Mode::Drive, &mut fake, line);
    assert_eq!(result.stopped, None, "{line}");
    fake.opened().to_vec()
}

/// The code `line` stopped with in drive mode, having opened nothing.
fn stops(fake: &mut FakePlatform, line: &str) -> ErrorCode {
    let result = run(Mode::Drive, fake, line);
    assert!(fake.opened().is_empty(), "{line}");
    stop_code(&result).unwrap_or_else(|| panic!("{line} ran"))
}

#[test]
fn drive_opens_an_app_by_its_whole_name_and_an_allowed_address() {
    let app = |name: &str| [OpenTarget::App(name.to_owned())];
    assert_eq!(opened(r#"open "Notepad""#), app("Notepad"));
    assert_eq!(opened(r#"open " character MAP ""#), app("Character Map"));
    assert_eq!(
        opened(r#"open "https://example.com/a""#),
        [OpenTarget::Address("https://example.com/a".to_owned())]
    );
}

#[test]
fn a_name_that_picks_no_app_or_two_opens_nothing() {
    let mut fake = machine();
    assert_eq!(
        stops(&mut fake, r#"open "note""#),
        ErrorCode::InvalidCommand
    );
    assert_eq!(
        stops(&mut fake, r#"open "Solitaire""#),
        ErrorCode::InvalidCommand
    );
    fake.set_installed(&["Excel", "excel"]);
    assert_eq!(
        stops(&mut fake, r#"open "Excel""#),
        ErrorCode::InvalidCommand
    );
}

#[test]
fn background_answers_needs_drive_and_opens_nothing() {
    for line in [r#"open "Notepad""#, r#"open "https://example.com""#] {
        let mut fake = machine();
        let result = run(Mode::Background, &mut fake, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{line}");
        assert!(fake.opened().is_empty(), "{line}");
    }
}

#[test]
fn a_dry_run_passes_the_line_and_looks_for_nothing_on_the_machine() {
    // No app is called that here, and a dry run does not find out.
    let mut fake = FakePlatform::new();
    fake.fail_next(crate::error::Error::new(ErrorCode::Io, "asked"));
    for line in [r#"open "Solitaire""#, r#"open "https://example.com""#] {
        let result = run(Mode::DryRun, &mut fake, line);
        assert_eq!((result.done, result.stopped), (1, None), "{line}");
    }
    assert!(fake.opened().is_empty());
}

#[test]
fn a_folder_and_another_scheme_wait_for_the_person_in_every_mode_that_opens() {
    for line in [r#"open "C:\\Users\\Sam""#, r#"open "mailto:a@b.c""#] {
        for mode in MODES {
            // Nobody answers.
            let mut fake = machine();
            let result = run(mode, &mut fake, line);
            let (code, asked) = match mode {
                Mode::DryRun | Mode::Guide => (ErrorCode::NeedsConfirm, 0),
                // It opens nothing on the person's desktop, so it asks nobody.
                Mode::Background => (ErrorCode::NeedsDrive, 0),
                Mode::Auto | Mode::Drive => (ErrorCode::NeedsConfirm, 1),
            };
            assert_eq!(stop_code(&result), Some(code), "{mode:?}: {line}");
            assert_eq!(fake.asked().len(), asked, "{mode:?}: {line}");
            assert!(fake.opened().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn their_yes_opens_a_folder_that_is_there_and_an_address_of_another_scheme() {
    for (line, target) in [
        (
            r#"open "C:\\Users\\Sam""#,
            OpenTarget::Folder(r"C:\Users\Sam".to_owned()),
        ),
        (
            r#"open "mailto:a@b.c""#,
            OpenTarget::Address("mailto:a@b.c".to_owned()),
        ),
    ] {
        let mut fake = machine();
        fake.answer(Answer::Yes);
        let result = run(Mode::Drive, &mut fake, line);
        assert_eq!(result.stopped, None, "{line}");
        assert_eq!(fake.opened(), [target], "{line}");
        assert_eq!(fake.asked().len(), 1, "{line}");
    }
}

#[test]
fn their_yes_opens_no_folder_that_is_not_there_and_no_file_address() {
    for (line, code) in [
        (r#"open "C:\\Users\\Nobody""#, ErrorCode::InvalidCommand),
        (r#"open "file:///C:/Users/Sam""#, ErrorCode::Unsupported),
        // Its scheme is allowed, so nobody is asked; it is no address.
        (
            r#"open "https://example.com/a b""#,
            ErrorCode::InvalidCommand,
        ),
    ] {
        let mut fake = machine();
        fake.answer(Answer::Yes);
        assert_eq!(stops(&mut fake, line), code, "{line}");
    }
}

#[test]
fn their_yes_opens_nothing_by_a_shell_address() {
    for line in [
        r#"open "shell:AppsFolder\\x""#,
        r#"open "SHELL:startup""#,
        r#"open "Shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}""#,
    ] {
        // Its scheme is not an allowed one, and it is refused all the same
        // before anyone is asked: a yes would open none of it.
        let mut fake = machine();
        assert_eq!(stops(&mut fake, line), ErrorCode::Unsupported, "{line}");
        let mut fake = machine();
        fake.answer(Answer::Yes);
        assert_eq!(stops(&mut fake, line), ErrorCode::Unsupported, "{line}");
        // They were not asked, and nothing was opened or posted.
        assert_eq!(fake.asked().len(), 0, "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
    // A session that lets `shell` addresses open unasked opens none either.
    let rules = RiskRules::new(&[], &[], &["shell".to_owned()]).unwrap();
    let actions = Actions {
        scroll_amount: SCROLL,
    };
    let mut session = Session::new(WINDOW, Mode::Drive, rules, Limits::default(), actions);
    let mut fake = machine();
    let result = session
        .run(&mut fake, 0, &batch(r#"open "shell:startup""#))
        .unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
    assert!(fake.opened().is_empty() && fake.asked().is_empty());
}

/// What `open` on `text` opened and whom it asked, in drive mode under the
/// table's rules, with the person's `answer` if they give one, and the code
/// it stopped with. The machine has a folder at `text`, character for
/// character, should that be a path.
fn table_row(text: &str, answer: Option<Answer>) -> (Vec<OpenTarget>, usize, Option<ErrorCode>) {
    let mut fake = machine();
    fake.set_installed(&["Notepad", "Visual Studio Code"]);
    fake.set_folders(&[text]);
    if let Some(answer) = answer {
        fake.answer(answer);
    }
    let actions = Actions {
        scroll_amount: SCROLL,
    };
    let limits = Limits::default();
    let mut session = Session::new(WINDOW, Mode::Drive, table::rules(), limits, actions);
    let command = Command::Open {
        what: text.to_owned(),
    };
    let result = session.run(&mut fake, 0, &[command]).unwrap();
    (
        fake.opened().to_vec(),
        fake.asked().len(),
        stop_code(&result),
    )
}

#[test]
fn nothing_the_table_refuses_or_asks_about_reaches_the_platform_unasked() {
    let mut wrong = Vec::new();
    for (text, kind, asks) in table::TABLE {
        let refusal = match kind {
            Read::Invalid => Some(ErrorCode::InvalidCommand),
            Read::Unsupported => Some(ErrorCode::Unsupported),
            Read::Address | Read::Folder | Read::App => None,
        };
        let whole = match kind {
            Read::Address => Some(OpenTarget::Address((*text).to_owned())),
            Read::App => Some(OpenTarget::App(text.trim().to_owned())),
            Read::Folder => Some(OpenTarget::Folder((*text).to_owned())),
            Read::Invalid | Read::Unsupported => None,
        };
        // Nobody answers: what the gate asks about is not opened, and what
        // it lets through is handed on as the very text it judged.
        let unasked = table_row(text, None);
        let expected = if *asks {
            let code = refusal.unwrap_or(ErrorCode::NeedsConfirm);
            (Vec::new(), usize::from(refusal.is_none()), Some(code))
        } else {
            (whole.clone().into_iter().collect(), 0, None)
        };
        if unasked != expected {
            wrong.push(format!("{text:?}: {unasked:?}, not {expected:?}"));
        }
        // Their yes opens nothing that is refused, which nobody is asked
        // about, and opens an address or a path that was asked about as the
        // very text that was judged, the spaces around it too.
        let approved = table_row(text, Some(Answer::Yes));
        let expected = match (refusal, kind) {
            (Some(code), _) => (Vec::new(), 0, Some(code)),
            (None, Read::Address | Read::Folder) if *asks => (whole.into_iter().collect(), 1, None),
            (None, _) => continue,
        };
        if approved != expected {
            wrong.push(format!("{text:?}, yes: {approved:?}, not {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_batch_whose_open_ran_looks_at_the_window_it_observed_and_does_no_more() {
    // With no snapshot to compare with, there is nothing to look at.
    let before = run(Mode::Drive, &mut machine(), r#"open "Notepad""#);
    assert_eq!((before.done, before.screen), (1, Screen::NotLooked));

    let mut fake = fixtures::fake();
    fake.set_installed(&["Notepad"]);
    let mut session = fixtures::session(Mode::Drive);
    let number = session.observe(&mut fake).unwrap().0;
    // No app is opened, so no line that acts ran.
    let refused = session.run(&mut fake, number, &batch(r#"open "note""#));
    assert_eq!(refused.unwrap().screen, Screen::NotLooked);
    // The session's window is the one observed, behind what was opened now
    // and showing what it showed: the looks read it, and that is all.
    let opened = session.run(&mut fake, number, &batch(r#"open "Notepad""#));
    let opened = opened.unwrap();
    assert_eq!((opened.done, opened.stopped), (1, None));
    assert_eq!(opened.screen, Screen::Unchanged { looks: 3 });
    assert_eq!(fake.opened(), [OpenTarget::App("Notepad".to_owned())]);
    assert!(fake.received().is_empty());
    // The snapshot is still the current one.
    let again = session.run(&mut fake, number, &batch("focus #4")).unwrap();
    assert_eq!((again.done, again.stopped), (1, None));
}

#[test]
fn the_error_of_a_name_that_picks_no_app_lists_as_many_names_as_the_setting_says() {
    let message = |open_names: usize| {
        let limits = Limits {
            open_names,
            ..Limits::default()
        };
        let mut fake = machine();
        let result = run_within(limits, Mode::Drive, &mut fake, r#"open "note""#);
        result.stopped.expect("no app is called that").error.message
    };
    let all = message(Limits::default().open_names);
    assert!(all.ends_with(r#"2 apps: "Notepad", "Notepad++""#), "{all}");
    let one = message(1);
    assert!(one.ends_with(r#"2 apps: "Notepad", and 1 more"#), "{one}");
    let none = message(0);
    assert!(none.ends_with("the names of 2 apps"), "{none}");
}
