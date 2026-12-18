//! `offhand act` in a real mode, against a scripted desktop. The dry run is
//! tested through the built binary, in `tests/cli.rs`.

use std::path::Path;

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle, Platform, RawElement};
use offhand_core::session::Screen;

use crate::act::{Outcome, run, screen_json};
use crate::args::{Cli, parse};
use crate::observe;
use crate::test_desktop::{MAIL_TITLE, desktop, golden, printed, window};

/// Runs `offhand act` with `options`, the test's config in front of them.
/// `screen` gives the platform, as `main` does.
fn act_with<'p>(
    options: &[&str],
    screen: impl FnOnce(&Config) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let config = config.display().to_string();
    let line = ["act", "--config", &config]
        .into_iter()
        .chain(options.iter().copied());
    let Cli::Act(args) = parse(line.map(str::to_owned)).unwrap() else {
        panic!("expected act");
    };
    run(&args, &mut std::io::empty(), screen)
}

pub fn act(platform: &mut FakePlatform, options: &[&str]) -> Result<Outcome, Error> {
    act_with(options, |_| Ok(platform))
}

/// The mark `offhand observe` prints for the mail window under `filters`,
/// and the lines after it.
pub fn observed(platform: &mut FakePlatform, filters: &[&str]) -> (String, String) {
    let line = ["observe", "--window", "103"].iter().chain(filters);
    let Cli::Observe(args) = parse(line.map(|arg| (*arg).to_owned())).unwrap() else {
        panic!("expected observe");
    };
    let seen = observe::run(&args, &Config::default(), platform).unwrap();
    let (text, data) = (seen.text, seen.data);
    let (first, rest) = text.split_once('\n').unwrap();
    let mark = first.strip_prefix("snapshot ").unwrap();
    assert_eq!(data["mark"], mark);
    (mark.to_owned(), rest.to_owned())
}

/// The mail window with its last list item renamed.
fn renamed() -> RawElement {
    let mut tree = desktop()
        .snapshot(offhand_core::platform::WindowHandle(103))
        .unwrap();
    tree.children[3].children[1].name = "Hello from Bo".to_owned();
    tree
}

fn press(handle: u64) -> Received {
    Received::Action(ElementHandle(handle), ElementAction::Press)
}

#[test]
fn background_runs_the_lines_on_the_window_the_mark_names() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let options = ["--mode", "background", "--app", "MAIL", "--snapshot", &mark];
    let ran = act(
        &mut platform,
        &[&options[..], &["click #7", "wait 1"]].concat(),
    )
    .unwrap();
    assert_eq!(platform.received(), [press(7)]);
    assert!(!ran.stopped());
    // The click acted, so the session looked at its window afterwards.
    let said =
        "background on the person's desktop: ran 2 lines\nno screen change seen in 3 looks\n";
    assert_eq!(ran.to_text(), said);
    assert_eq!(printed("act", ran.to_json()), golden("act_ran.json"));

    // No line of this batch acts, so nothing is looked at.
    let ran = act(&mut platform, &[&options[..], &["wait 1"]].concat()).unwrap();
    let said = "background on the person's desktop: ran 1 line\n";
    assert_eq!(ran.to_text(), said);
    assert_eq!(ran.to_json()["screen"], screen_json(&Screen::NotLooked));
}

/// A window that cannot be read after the lines ran is no failure of the
/// batch: the command says so and still ends with 0.
#[test]
fn a_window_that_cannot_be_read_afterwards_leaves_the_batch_its_result() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    // The windows, the stop key and the snapshot, then the line's four
    // requests: the first read of the first look fails.
    platform.fail_after(3 + 4, Error::new(ErrorCode::Io, "the app hung"));
    let window = ["--mode", "background", "--app", "MAIL", "--snapshot", &mark];
    let ran = act(&mut platform, &[&window[..], &["click #7"]].concat()).unwrap();
    assert_eq!(platform.received(), [press(7)]);
    assert!(!ran.stopped());
    let said = "background on the person's desktop: ran 1 line\nscreen not read after 0 looks: io: the app hung\n";
    assert_eq!(ran.to_text(), said);
    assert_eq!(ran.to_json()["screen"]["state"], "unknown");
}

/// The safety gate and the stop key stand in front of this entry point too:
/// nobody answers the fake's question, so the risky line does not run.
#[test]
fn a_risky_line_waits_for_the_person_and_the_stop_key_is_watched() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let options = [
        "--mode",
        "background",
        "--window",
        "103",
        "--snapshot",
        &mark,
    ];
    let ran = act(&mut platform, &[&options[..], &["click #2"]].concat()).unwrap();
    assert!(ran.stopped());
    assert_eq!(ran.to_json()["stopped"]["code"], "needs_confirm");
    assert_eq!(platform.asked().len(), 1);
    assert_eq!(platform.watched().len(), 1);
    assert!(platform.received().is_empty());
}

/// Drive mode takes the same path to the same session, which posts input.
#[test]
fn drive_posts_input_to_the_window_the_mark_names() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let options = ["--mode", "drive", "--window", "103", "--snapshot", &mark];
    let ran = act(&mut platform, &[&options[..], &["type \"hi\""]].concat()).unwrap();
    assert_eq!(
        ran.to_text(),
        "drive on the person's desktop: ran 1 line\nno screen change seen in 3 looks\n"
    );
    let posted = |received: &Received| matches!(received, Received::Input(_));
    assert!(!platform.received().is_empty());
    assert!(platform.received().iter().all(posted));
}

/// The person takes the mouse 300 ms into the batch, the default grace
/// time: the command reports the pause as a batch that stopped.
#[test]
fn the_persons_own_input_ends_a_drive_batch_as_a_stop_does() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let at = std::time::Duration::from_millis(300);
    platform.person().acts_after(0, at);
    let options = ["--mode", "drive", "--window", "103", "--snapshot", &mark];
    let lines = ["type \"hi\"", "click #2"];
    let ran = act(&mut platform, &[&options[..], &lines[..]].concat()).unwrap();
    assert!(ran.stopped() && platform.received().is_empty());
    let paused = "drive on the person's desktop: ran 0 lines\nline 1 stopped the batch: refused: \
                  input that offhand did not post was seen: the person at the machine used their \
                  own mouse or keyboard, or another program posted input. The session is paused \
                  and runs no line until the person says it may go on\ndropped 1 line\n";
    assert_eq!(ran.to_text(), paused);
}

/// The mark is the whole window's, and an element keeps its id under a
/// filter: what `observe --role` printed as #7 is what `click #7` presses.
#[test]
fn a_ref_printed_under_a_filter_names_the_same_element() {
    let mut platform = desktop();
    let (whole, _) = observed(&mut platform, &[]);
    let filters = ["--role", "listitem", "--text", "ana"];
    let (mark, listed) = observed(&mut platform, &filters);
    assert_eq!(
        listed.lines().last(),
        Some("  #7 listitem \"Hello from Ana\" click")
    );
    assert_eq!(listed.lines().count(), 2, "{listed}");
    assert_eq!(mark, whole);
    for filters in [&["--interactive"][..], &["--within", "#5"][..]] {
        assert_eq!(observed(&mut platform, filters).0, whole, "{filters:?}");
    }

    let options = [
        "--mode",
        "background",
        "--window",
        "103",
        "--snapshot",
        &mark,
        "click #7",
    ];
    act(&mut platform, &options).unwrap();
    assert_eq!(platform.received(), [press(7)]);
}

#[test]
fn a_window_that_changed_since_the_snapshot_is_stale() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let mut mail = window(103, "mail", MAIL_TITLE);
    mail.focused = true;
    platform.set_window(mail, renamed());
    let options = [
        "--mode",
        "background",
        "--window",
        "103",
        "--snapshot",
        &mark,
    ];
    // No line runs, though only the second names what changed.
    let error = act(
        &mut platform,
        &[&options[..], &["click #6", "click #7"]].concat(),
    );
    let error = error.err().expect("the batch is refused");
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(error.message.contains("`offhand observe` again"), "{error}");
    assert!(platform.received().is_empty());
    assert_ne!(observed(&mut platform, &[]).0, mark);
}

#[test]
fn a_mark_that_is_not_the_windows_is_stale() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    for wrong in [
        "",
        "1",
        "0000000000000000",
        &mark.to_uppercase(),
        &format!("{mark}0"),
    ] {
        // The mark of the mail window, handed in with another window.
        let options = [
            "--mode",
            "drive",
            "--window",
            "103",
            "--snapshot",
            wrong,
            "click #7",
        ];
        let error = act(&mut platform, &options).err().expect("refused");
        assert_eq!(error.code, ErrorCode::StaleRef, "{wrong:?}");
    }
    let options = [
        "--mode",
        "background",
        "--window",
        "101",
        "--snapshot",
        &mark,
        "wait 1",
    ];
    let error = act(&mut platform, &options).err().expect("refused");
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(platform.received().is_empty());
}

/// Two apps can show the same dialog, element for element: the mark read
/// from one runs nothing in the other, however the other was chosen.
#[test]
fn the_mark_of_a_window_is_stale_in_a_window_with_the_same_elements() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let same = platform
        .snapshot(offhand_core::platform::WindowHandle(103))
        .unwrap();
    platform.set_window(window(105, "other", MAIL_TITLE), same);
    for choice in [["--window", "105"], ["--app", "other"]] {
        let options = [
            "--mode",
            "background",
            choice[0],
            choice[1],
            "--snapshot",
            &mark,
            "click #7",
        ];
        let error = act(&mut platform, &options).err().expect("refused");
        assert_eq!(error.code, ErrorCode::StaleRef, "{choice:?}");
        assert!(platform.received().is_empty(), "{choice:?}");
    }
    // The mark is still good where it was read.
    let options = ["--mode", "background", "--window", "103", "--snapshot"];
    act(
        &mut platform,
        &[&options[..], &[&mark, "click #7"]].concat(),
    )
    .unwrap();
    assert_eq!(platform.received(), [press(7)]);
}

#[test]
fn a_line_that_stops_the_batch_is_reported_with_its_code() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let options = [
        "--mode",
        "background",
        "--window",
        "103",
        "--snapshot",
        &mark,
    ];
    let lines = ["click #7", "type \"hi\"", "click #6"];
    let ran = act(&mut platform, &[&options[..], &lines[..]].concat()).unwrap();
    assert_eq!(platform.received(), [press(7)]);
    assert!(ran.stopped());
    assert_eq!(ran.to_text(), golden("act_stopped.txt"));
    assert_eq!(printed("act", ran.to_json()), golden("act_stopped.json"));
}

#[test]
fn a_real_mode_needs_a_window_and_a_mark() {
    let unasked = |_: &Config| -> Result<&mut dyn Platform, Error> {
        panic!("the screen is read only once the arguments have passed")
    };
    for (mode, options) in [
        ("background", &["click #7"][..]),
        ("drive", &["--window", "103", "click #7"][..]),
        (
            "background",
            &["--snapshot", "0123456789abcdef", "click #7"][..],
        ),
    ] {
        let error = act_with(&[&["--mode", mode][..], options].concat(), unasked);
        let error = error.err().expect("refused");
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{options:?}");
        assert!(
            error
                .message
                .starts_with(&format!("{mode} mode acts on one window"))
        );
        for option in ["--window, --app or --title", "--snapshot"] {
            assert!(error.message.contains(option), "{error}");
        }
    }
}

#[test]
fn a_window_choice_that_fits_none_or_several_is_refused() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    for (choice, message) in [
        (["--app", "paint"], "no window belongs to the app `paint`"),
        (
            ["--app", "notepad"],
            "more than one window belongs to the app `notepad`",
        ),
    ] {
        let options = [
            "--mode",
            "background",
            choice[0],
            choice[1],
            "--snapshot",
            &mark,
            "wait 1",
        ];
        let error = act(&mut platform, &options).err().expect("refused");
        assert_eq!(error.code, ErrorCode::InvalidArgs);
        assert!(error.message.starts_with(message), "{error}");
    }
}

/// What Linux and macOS answer: `this_os::platform` has none to give there.
#[test]
fn a_real_mode_with_no_platform_keeps_the_platforms_error() {
    let none = |_: &Config| -> Result<&mut dyn Platform, Error> {
        Err(Error::new(ErrorCode::Unsupported, "no screen here"))
    };
    let options = [
        "--mode",
        "background",
        "--window",
        "103",
        "--snapshot",
        "0",
        "wait 1",
    ];
    let error = act_with(&options, none).err().expect("refused");
    assert_eq!(
        (error.code, error.message.as_str()),
        (ErrorCode::Unsupported, "no screen here")
    );
}

#[test]
fn a_dry_run_reads_no_screen_whatever_it_is_given() {
    let unasked =
        |_: &Config| -> Result<&mut dyn Platform, Error> { panic!("a dry run reads no screen") };
    let options = ["--window", "103", "--snapshot", "0", "click #7"];
    let planned = act_with(&options, unasked).unwrap();
    assert!(!planned.stopped());
    let said = "dry-run on the person's desktop: nothing was done\n";
    assert!(planned.to_text().starts_with(said));
}
