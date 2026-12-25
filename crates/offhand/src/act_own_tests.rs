//! `offhand act --desktop`, against a scripted desktop that stands for the
//! agent's own: the mail window is the app the lines open.

use std::path::Path;

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle, OpenTarget, Platform};

use crate::act::{Outcome, run_on};
use crate::args::{Cli, parse};
use crate::test_desktop::{desktop, mail_to_open};

/// Runs `offhand act` with `options` and the config file `config` of the
/// test fixtures. `screen` gives the platform, as `main` does, and hears
/// which desktop it is for.
fn act_with<'p>(
    config: &str,
    options: &[&str],
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{config}"));
    let config = config.display().to_string();
    let line = ["act", "--config", &config]
        .into_iter()
        .chain(options.iter().copied());
    let parsed = parse(line.map(str::to_owned))?;
    let (desktop, args) = if let Cli::ActOn(desktop, args) = parsed {
        (Some(desktop), args)
    } else if let Cli::Act(args) = parsed {
        (None, args)
    } else {
        panic!("expected act, not {parsed:?}")
    };
    run_on(&args, desktop, &mut std::io::empty(), screen)
}

/// The same with every setting at its default, on a platform that says
/// which desktop it was asked for.
fn act(platform: &mut FakePlatform, options: &[&str]) -> (Result<Outcome, Error>, Option<Desktop>) {
    let mut asked = None;
    let outcome = act_with("empty.toml", options, |_, desktop| {
        asked = Some(desktop);
        Ok(platform)
    });
    (outcome, asked)
}

/// The scripted desktop, with an app to open.
fn machine() -> FakePlatform {
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    platform
}

const OWN: [&str; 4] = ["--mode", "background", "--desktop", "own"];

#[test]
fn the_lines_open_the_app_then_run_on_the_window_named() {
    let mut platform = machine();
    let lines = ["--app", "MAIL", "open \"Mail\"", "wait 1", "click #7"];
    let (ran, asked) = act(&mut platform, &[&OWN[..], &lines[..]].concat());
    let ran = ran.unwrap();
    assert_eq!(asked, Some(Desktop::Own), "the platform is made for it");
    assert_eq!(platform.opened(), [OpenTarget::App("Mail".to_owned())]);
    let press = Received::Action(ElementHandle(7), ElementAction::Press);
    assert_eq!(platform.received(), [press]);
    assert!(!ran.stopped());
    // The lines of the whole batch are counted, and the click looked.
    let said = "background on the agent's own desktop: ran 3 lines\nno screen change seen in 3 \
                looks\n";
    assert_eq!(ran.to_text(), said);
    assert_eq!(ran.to_json()["desktop"], "own");
}

#[test]
fn the_window_is_named_by_the_name_the_app_was_opened_by_too() {
    let mut platform = machine();
    platform.set_installed(&["Post Office"]);
    platform.set_program("Post Office", "mail");
    let lines = ["--app", "post office", "open \"Post Office\"", "click #7"];
    let (ran, _) = act(&mut platform, &[&OWN[..], &lines[..]].concat());
    assert!(!ran.unwrap().stopped());
    let press = Received::Action(ElementHandle(7), ElementAction::Press);
    assert_eq!(platform.received(), [press]);
}

#[test]
fn lines_that_only_open_need_no_window() {
    let mut platform = machine();
    let (ran, _) = act(&mut platform, &[&OWN[..], &["open \"Mail\""]].concat());
    let said = "background on the agent's own desktop: ran 1 line\n";
    assert_eq!(ran.unwrap().to_text(), said);
    assert_eq!(platform.opened().len(), 1);
}

/// What the platform notes at the `open` is not lost with the lines that
/// follow it in the window.
#[test]
fn a_note_of_the_platform_ends_the_answer_and_is_told_once() {
    let mut platform = machine();
    platform.note("the browser has an empty profile");
    let lines = ["--app", "MAIL", "open \"Mail\"", "click #7"];
    let line = [&OWN[..], &lines[..]].concat();
    let ran = act(&mut platform, &line).0.unwrap();
    let said = "background on the agent's own desktop: ran 2 lines\nno screen change seen in 3 \
                looks\nthe browser has an empty profile\n";
    assert_eq!(ran.to_text(), said);
    assert_eq!(
        ran.to_json()["notes"][0],
        "the browser has an empty profile"
    );
    let ran = act(&mut platform, &line).0.unwrap();
    assert_eq!(ran.to_json().get("notes"), None);
}

#[test]
fn a_line_that_stops_is_counted_from_the_first_line_of_the_batch() {
    let mut platform = machine();
    // `move` needs the pointer, which that desktop does not have.
    let lines = [
        "--title",
        "inbox",
        "open \"Mail\"",
        "click #7",
        "move #7",
        "wait 1",
    ];
    let (ran, _) = act(&mut platform, &[&OWN[..], &lines[..]].concat());
    let ran = ran.unwrap();
    assert!(ran.stopped());
    let json = ran.to_json();
    assert_eq!((&json["done"], &json["dropped"]), (&2.into(), &1.into()));
    assert_eq!(json["stopped"]["line"], 3);
    assert_eq!(json["stopped"]["code"], "needs_drive");
    let message = json["stopped"]["message"].as_str().unwrap();
    assert!(message.contains("the agent's own desktop"), "{message}");

    // An app that is not installed stops the batch at its `open`, and the
    // lines for the window are dropped with it.
    let mut platform = machine();
    let lines = ["--app", "MAIL", "open \"Solitaire\"", "click #7"];
    let (ran, _) = act(&mut platform, &[&OWN[..], &lines[..]].concat());
    let json = ran.unwrap().to_json();
    assert_eq!((&json["done"], &json["dropped"]), (&0.into(), &1.into()));
    assert_eq!(json["stopped"]["line"], 1);
    assert!(platform.received().is_empty());
}

#[test]
fn what_names_a_window_shown_before_the_run_is_refused_and_nothing_is_asked() {
    for (options, said) in [
        (
            &["--app", "MAIL", "--snapshot", "abc", "click #7"][..],
            "--snapshot",
        ),
        (&["--window", "103", "click #7"][..], "--window"),
        // No window has the keyboard there, so one is named.
        (&["open \"Mail\"", "click #7"][..], "--app or --title"),
    ] {
        let mut platform = machine();
        let (refused, _) = act(&mut platform, &[&OWN[..], options].concat());
        let refused = refused.err().expect("the options are refused");
        assert_eq!(refused.code, ErrorCode::InvalidArgs, "{options:?}");
        assert!(refused.message.contains(said), "{options:?}: {refused}");
        assert!(platform.opened().is_empty(), "{options:?}");
        assert!(platform.received().is_empty(), "{options:?}");
    }
}

#[test]
fn drive_mode_refuses_it_and_a_dry_run_takes_no_notice() {
    let mut platform = machine();
    let drive = ["--mode", "drive", "--desktop", "own", "open \"Mail\""];
    let (refused, asked) = act(&mut platform, &drive);
    let refused = refused.err().expect("drive mode has one desktop");
    assert_eq!(refused.code, ErrorCode::InvalidArgs);
    assert!(
        refused.message.contains("background mode only"),
        "{refused}"
    );
    assert_eq!(asked, None, "no platform was made");

    for mode in [&["--mode", "dry-run"][..], &[]] {
        let lines = ["--desktop", "own", "open \"Mail\"", "click #7"];
        let (planned, asked) = act(&mut platform, &[mode, &lines[..]].concat());
        let planned = planned.unwrap();
        assert!(matches!(planned, Outcome::Planned(_)));
        assert_eq!(planned.to_json()["mode"], "dry-run");
        assert_eq!(asked, None, "a dry run reads no screen");
    }
    assert!(platform.opened().is_empty());
}

#[test]
fn the_persons_desktop_is_the_default_and_can_be_named() {
    for options in [&[][..], &["--desktop", "person"]] {
        let mut platform = machine();
        let lines = ["--mode", "background", "--app", "MAIL", "open \"Mail\""];
        let (refused, asked) = act(&mut platform, &[options, &lines[..]].concat());
        // As ever there: a window and its mark, before anything is asked.
        assert_eq!(
            refused.err().map(|error| error.code),
            Some(ErrorCode::InvalidArgs)
        );
        assert_eq!(asked, None);
    }
    for bad in [
        &["act", "--desktop", "mine", "wait 1"][..],
        &["act", "wait 1", "--desktop"],
    ] {
        let parsed = parse(bad.iter().map(|arg| (*arg).to_owned()));
        assert_eq!(parsed.unwrap_err().code, ErrorCode::InvalidArgs, "{bad:?}");
    }
}

#[test]
fn the_setting_chooses_the_desktop_of_a_background_run_that_names_none() {
    // `own_desktop.toml` sets default_desktop = "own".
    let run = |options: &[&str]| {
        let mut platform = machine();
        let mut asked = None;
        let outcome = act_with("own_desktop.toml", options, |_, desktop| {
            asked = Some(desktop);
            Ok(&mut platform)
        });
        (outcome.map(|outcome| outcome.to_text()), asked)
    };
    let (ran, asked) = run(&["--mode", "background", "open \"Mail\""]);
    let said = "background on the agent's own desktop: ran 1 line\n";
    assert_eq!(ran.as_deref(), Ok(said));
    assert_eq!(asked, Some(Desktop::Own));
    // What the run names outranks the setting.
    let person = [
        "--mode",
        "background",
        "--desktop",
        "person",
        "open \"Mail\"",
    ];
    let (refused, asked) = run(&person);
    assert_eq!(
        refused.map_err(|error| error.code),
        Err(ErrorCode::InvalidArgs)
    );
    assert_eq!(asked, None);
    // The setting speaks of background mode: a drive run is not refused
    // for it, and asks for its window on the person's desktop as ever.
    let (refused, _) = run(&["--mode", "drive", "open \"Mail\""]);
    let refused = refused.unwrap_err();
    assert!(
        refused.message.contains("drive mode acts on one window"),
        "{refused}"
    );
}

/// A run that is on the person's desktop under a setting, or a flag, that
/// asks for the agent's own says so: its result names the desktop it is on,
/// and one sentence says why it is not the other.
#[test]
fn a_run_that_is_not_on_the_desktop_asked_for_says_so() {
    let asked_for = "the agent's own desktop was asked for, and it is for background mode: ";
    // A drive run under `default_desktop = "own"`, with its window and mark.
    let mut platform = machine();
    let (mark, _) = crate::act_tests::observed(&mut platform, &[]);
    let options = ["--mode", "drive", "--window", "103", "--snapshot", &mark];
    let drive = [&options[..], &["type \"hi\""]].concat();
    let mut asked = None;
    let ran = act_with("own_desktop.toml", &drive, |_, desktop| {
        asked = Some(desktop);
        Ok(&mut platform)
    });
    let ran = ran.unwrap();
    assert_eq!(asked, Some(Desktop::Person));
    let said = format!(
        "drive on the person's desktop: ran 1 line\n{asked_for}drive mode runs on the person's \
         desktop\nno screen change seen in 3 looks\n"
    );
    assert_eq!(ran.to_text(), said);
    assert_eq!(ran.to_json()["desktop"], "person");

    // A dry run that names the agent's own desktop.
    let mut platform = machine();
    let (planned, _) = act(&mut platform, &["--desktop", "own", "open \"Mail\""]);
    let planned = planned.unwrap();
    let said = format!(
        "dry-run on the person's desktop: nothing was done\n{asked_for}a dry run acts on \
         nothing, and what it reads is on the person's desktop\nno screen was read: a name in \
         a line was checked, and no other label or password field\n  allow    open \"Mail\"\n"
    );
    assert_eq!(planned.to_text(), said);
    assert_eq!(planned.to_json()["desktop"], "person");
}

#[test]
fn a_run_whose_watch_window_could_not_be_made_says_so_and_no_other_result_changes() {
    use offhand_core::desktop::Shown;
    use serde_json::json;

    use crate::act_own::unseen;

    let result = || ("ran 1 line\n".to_owned(), json!({ "done": 1 }));
    let failed = Shown::Failed("Windows could not make the watch window: no".to_owned());
    let (text, data) = unseen(Some(&failed), result());
    let said = "the person is not shown this desktop: Windows could not make the watch window: no";
    assert_eq!(text, format!("ran 1 line\n{said}\n"));
    assert_eq!(data, json!({ "done": 1, "watch": said, "watched": false }));
    // Shown and turned off: the text is as it was, and the JSON tells them
    // apart. A run on the person's desktop is as it was.
    for (shown, watched) in [(Shown::Yes, true), (Shown::Off, false)] {
        let (text, data) = unseen(Some(&shown), result());
        assert_eq!(text, "ran 1 line\n", "{shown:?}");
        assert_eq!(data, json!({ "done": 1, "watched": watched }), "{shown:?}");
    }
    assert_eq!(unseen(None, result()), result());
}

/// `offhand act` as `main` runs it, with a scripted platform in place of
/// the one for this OS: what was said of the watch window when it was made,
/// and what the platform answers when the lines have run. It gives the
/// text printed and the desktop the platform was asked for.
fn watched(
    options: &[&str],
    said: Option<offhand_core::desktop::Shown>,
    shown_at_the_end: bool,
) -> (String, Desktop) {
    let line = ["act", "open \"Mail\""]
        .into_iter()
        .chain(options.iter().copied());
    let parsed = parse(line.map(str::to_owned)).unwrap();
    let (desktop, _) = parsed.place();
    let (Cli::Act(args) | Cli::ActOn(_, args) | Cli::ActNoWatch(_, args)) = parsed else {
        panic!("expected act, not {parsed:?}")
    };
    let (mut asked, stdin) = (None, &mut std::io::empty());
    let (result, stopped) = crate::act_own::run_watched(&args, desktop, stdin, |_, on| {
        asked = Some(on);
        let mut platform = machine();
        platform.set_shown(shown_at_the_end);
        Ok((Box::new(platform), said))
    });
    assert!(!stopped);
    (
        result.unwrap().0,
        asked.expect("a real mode asks for a platform"),
    )
}

#[test]
fn the_result_of_a_run_says_when_the_person_was_not_shown_the_desktop() {
    use offhand_core::desktop::Shown;

    let ran = "background on the agent's own desktop: ran 1 line\n";
    // Shown from the first line to the last, or turned off: as it was.
    assert_eq!(
        watched(&OWN, Some(Shown::Yes), true),
        (ran.to_owned(), Desktop::Own)
    );
    assert_eq!(watched(&OWN, Some(Shown::Off), false).0, ran);
    // The watch window could not be made: what `make` said reaches the
    // result, whatever a platform answers afterwards.
    let failed = Shown::Failed("no window".to_owned());
    let not_shown = "the person is not shown this desktop";
    let said = watched(&OWN, Some(failed), true).0;
    assert_eq!(said, format!("{ran}{not_shown}: no window\n"));
    // It was made, and the platform, asked at the end, says it is gone.
    let said = watched(&OWN, Some(Shown::Yes), false).0;
    let lost = "the watch window was there, is lost, and has not been put back";
    assert_eq!(said, format!("{ran}{not_shown}: {lost}\n"));
    // A platform that says nothing of a watch window: nothing is added.
    assert_eq!(watched(&OWN, None, false).0, ran);
}

#[test]
fn lines_that_name_their_elements_run_in_the_app_and_a_text_is_answered() {
    let mut platform = mail_to_open();
    let lines = [
        "open \"Mail\"",
        "wait \"2 messages\"",
        "click \"hello from ana\"",
    ];
    let named = ["--app", "mail", "--text", "messages"];
    let (ran, _) = act(&mut platform, &[&OWN[..], &named[..], &lines[..]].concat());
    let ran = ran.unwrap();
    let press = Received::Action(ElementHandle(7), ElementAction::Press);
    assert_eq!(platform.received(), [press]);
    // That desktop ends with the run, so its window has no mark to give.
    let said = "background on the agent's own desktop: ran 3 lines\n#5 list \"Messages\" scroll\n\
                #8 text \"2 messages\"\n";
    assert_eq!(ran.to_text(), said);
    let held = &ran.to_json()["text"];
    assert!(held["mark"].is_null() && held["snapshot"].is_object());
}
