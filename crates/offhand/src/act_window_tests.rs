//! `window` lines through `offhand act`, against the scripted desktop: the
//! mail window, which has the keyboard, on one display it fits.

use std::path::Path;

use offhand_core::actions::WindowChange;
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{Display, MadeBy, Platform, WindowHandle};

use crate::act::run_on;
use crate::act_tests::{act, observed};
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

const MAIL: WindowHandle = WindowHandle(103);
const LINES: [&str; 6] = [
    "window front",
    "window move 100,80",
    "window resize 700x500",
    "window minimize",
    "window maximize",
    "window restore",
];

fn machine() -> FakePlatform {
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    let bounds = Bounds {
        x: -1920,
        y: 0,
        width: 3840,
        height: 1080,
    };
    platform.set_displays(vec![Display {
        number: 1,
        bounds,
        scale_percent: 100,
        primary: true,
    }]);
    platform
}

fn mail(platform: &mut FakePlatform) -> Bounds {
    let listed = platform.windows().expect("the fake lists");
    let mail = listed.into_iter().find(|window| window.handle == MAIL);
    mail.expect("the mail window is listed").bounds
}

/// The app was closed and started again, and its new window got the handle of
/// the old one and shows the same elements.
#[test]
fn a_new_window_with_the_handle_and_the_elements_of_the_old_one_is_stale() {
    let mut platform = desktop();
    let made = |started| MadeBy::Process { id: 7, started };
    platform.set_made_by(MAIL, made(100));
    let (mark, _) = observed(&mut platform, &[]);
    assert_eq!(observed(&mut platform, &[]).0, mark);
    platform.set_made_by(MAIL, made(200));
    let options = ["--mode", "background", "--window", "103", "--snapshot"];
    let error = act(
        &mut platform,
        &[&options[..], &[&mark, "click #7"]].concat(),
    );
    let error = error.err().expect("the batch is refused");
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(platform.received().is_empty());
    // What is read of the new one works.
    let (mark, _) = observed(&mut platform, &[]);
    act(
        &mut platform,
        &[&options[..], &[&mark, "click #7"]].concat(),
    )
    .unwrap();
    assert_eq!(platform.received().len(), 1);
}

#[test]
fn a_dry_run_allows_each_window_line_and_asks_the_desktop_nothing() {
    let mut platform = machine();
    let planned = act(&mut platform, &LINES).expect("the lines parse");
    let text = planned.to_text();
    for line in LINES {
        assert!(text.contains(&format!("  allow    {line}\n")), "{text}");
    }
    assert!(platform.window_changes().is_empty());
}

#[test]
fn drive_runs_them_on_the_window_the_mark_names() {
    let mut platform = machine();
    let (mark, _) = observed(&mut platform, &[]);
    let options = ["--mode", "drive", "--window", "103", "--snapshot", &mark];
    let lines = ["window move 100,80", "window resize 700x500"];
    let ran = act(&mut platform, &[&options[..], &lines[..]].concat());
    let ran = ran.expect("the batch runs");
    assert!(!ran.stopped(), "{}", ran.to_text());
    let text = ran.to_text();
    assert!(text.starts_with("drive on the person's desktop: ran 2 lines\n"));
    let now = mail(&mut platform);
    assert_eq!((now.x, now.y, now.width, now.height), (100, 80, 700, 500));
    assert!(platform.received().is_empty(), "no input is posted for it");
}

#[test]
fn background_leaves_the_persons_desktop_as_it_is() {
    for line in LINES {
        let mut platform = machine();
        let (mark, _) = observed(&mut platform, &[]);
        let options = ["--mode", "background", "--app", "MAIL", "--snapshot", &mark];
        let ran = act(&mut platform, &[&options[..], &[line]].concat());
        let json = ran.expect("the batch is taken").to_json();
        assert_eq!(json["stopped"]["code"], "needs_drive", "{line}");
        assert_eq!(json["stopped"]["line"], 1, "{line}");
        assert!(platform.window_changes().is_empty(), "{line}");
    }
}

#[test]
fn background_runs_them_on_the_agents_own_desktop_except_the_front() {
    let own = |lines: &[&str]| {
        let mut platform = machine();
        let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
        let config = config.display().to_string();
        let options = ["act", "--config", &config, "--mode", "background"];
        let named = ["--desktop", "own", "--app", "MAIL", "open \"Mail\""];
        let line = options.iter().chain(&named).chain(lines);
        let parsed = parse(line.map(|word| (*word).to_owned())).expect("the options parse");
        let Cli::ActOn(desktop, args) = parsed else {
            panic!("expected act on a desktop, not {parsed:?}");
        };
        assert_eq!(desktop, Desktop::Own);
        let ran = run_on(&args, Some(desktop), &mut std::io::empty(), |_, _| {
            Ok(&mut platform)
        });
        let json = ran.expect("the batch is taken").to_json();
        (json, platform.window_changes().to_vec())
    };
    let (json, asked) = own(&["window minimize", "window restore", "window maximize"]);
    assert_eq!(
        (&json["done"], &json["desktop"]),
        (&4.into(), &"own".into())
    );
    assert!(json["stopped"].is_null(), "{json}");
    let changes = [
        WindowChange::Minimize,
        WindowChange::Restore,
        WindowChange::Maximize,
    ];
    assert_eq!(asked, changes.map(|change| (MAIL, change)));

    let (json, asked) = own(&["window front", "window minimize"]);
    assert_eq!(json["stopped"]["code"], "unsupported", "{json}");
    assert_eq!(
        (&json["stopped"]["line"], &json["dropped"]),
        (&2.into(), &1.into())
    );
    assert!(asked.is_empty());
}

#[test]
fn a_dry_run_refuses_a_size_no_display_could_show() {
    let mut platform = machine();
    let Err(error) = act(&mut platform, &["window resize 0x0"]) else {
        panic!("a dry run allowed a window of no size");
    };
    assert_eq!(error.code.as_str(), "invalid_command");
    assert!(error.message.contains("at least 64x64"), "{error}");
    let planned = act(&mut platform, &["window resize 64x64"]).expect("the least size");
    assert!(
        planned
            .to_text()
            .contains("  allow    window resize 64x64\n")
    );
    assert!(platform.window_changes().is_empty());
}

/// A list with rows that its app has not loaded is named, by `observe` and
/// by `act`, when no element holds the text.
#[test]
fn a_text_that_is_not_found_comes_with_the_rows_that_were_not_searched() {
    let mut platform = machine();
    let mut tree = platform.snapshot(MAIL).unwrap();
    tree.children[3].state.rows_unread = true;
    let windows = platform.windows().unwrap();
    let window = windows.into_iter().find(|window| window.handle == MAIL);
    platform.set_window(window.unwrap(), tree);
    let hint = "rows not searched, as the app has not loaded them, in #5 list \"Messages\": \
                `scroll` #5 and search again\n";
    let (mark, seen) = observed(&mut platform, &["--text", "nowhere"]);
    assert!(seen.ends_with(&format!("\" focused\n{hint}")), "{seen}");
    let options = ["--mode", "background", "--app", "MAIL", "--text", "nowhere"];
    let own = ["--snapshot", &mark, "click #7"];
    let ran = act(&mut platform, &[&options[..], &own[..]].concat()).unwrap();
    let said = ran.to_text();
    let none = format!("\nno element holds the text\n{hint}");
    assert!(said.ends_with(&none), "{said}");
}

#[test]
fn a_text_is_answered_under_the_mark_the_next_run_takes() {
    let mut platform = machine();
    let (mark, _) = observed(&mut platform, &[]);
    let options = ["--mode", "background", "--app", "mail", "--text"];
    let mut run = |mark: &str, text: &str, line: &str| {
        let own = [text, "--snapshot", mark, line];
        let ran = act(&mut platform, &[&options[..], &own[..]].concat());
        ran.expect("the batch runs").to_text()
    };
    let said = run(&mark, "ana", "click \"Hello from Ana\"");
    let held = format!("\nsnapshot {mark}\n#7 listitem \"Hello from Ana\" click\n");
    assert!(said.ends_with(&held), "{said}");
    let none = run(&mark, "nowhere", "click #7");
    assert!(none.ends_with("\nno element holds the text\n"), "{none}");
    assert!(!none.contains("early"), "nothing changed, and it says so");
    // A batch that stopped says why, and no more.
    let stopped = run(&mark, "ana", "click #3");
    assert!(stopped.ends_with("dropped 0 lines\n"), "{stopped}");
}

/// A text that is not found in a browser whose page did not come may be in
/// that page.
#[test]
fn a_text_that_no_element_holds_comes_with_the_page_that_was_not_there() {
    let mut platform = machine();
    let mut tree = platform.snapshot(WindowHandle(103)).expect("is there");
    tree.state.page_unread = true;
    let windows = platform.windows().expect("the desktop is scripted");
    let mail = windows.into_iter().find(|window| window.handle.0 == 103);
    platform.set_window(mail.expect("is listed"), tree);
    let (mark, _) = observed(&mut platform, &[]);
    let options = ["--mode", "background", "--app", "mail", "--text", "nowhere"];
    let own = ["--snapshot", &mark, "click #7"];
    let ran = act(&mut platform, &[&options[..], &own[..]].concat()).expect("the batch runs");
    let said = ran.to_text();
    let hint =
        "\nno element holds the text\nno web page is listed, only the frame of the browser: ";
    assert!(said.contains(hint), "{said}");
}
