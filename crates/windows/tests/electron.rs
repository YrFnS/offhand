//! Measurements, not checks: an app built on Electron, which offhand had
//! never read or acted on (issue 214). Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test electron -- --ignored --nocapture`.
//!
//! Electron itself is no part of this repository. The variable
//! `OFFHAND_TEST_ELECTRON` names its program file, which GitHub's workflow
//! downloads for the check "windows desktop"; where it names none, each
//! test says so and starts nothing. The app is a stand-in of the test's own
//! (`electron/app`): one window whose page, a file, has a text field, two
//! buttons, a check box, a list of three options, and a line that starts
//! "told:", into which the page writes what it was told of.
//!
//! The app is started as any Electron app is, with no switch. Chromium makes
//! the elements of a page only once something asks for them, and offhand's
//! read of a browser's window is what asks (`tree/page.rs`).
//!
//! 1. On the person's desktop, behind a Character Map that the test starts
//!    and brings to the front: under which app's name the window is listed,
//!    what `observe` reads and how long the page takes, then `set`, `click`,
//!    `toggle` and `select`, each with what is read back. This one is a
//!    check as well, of what a run on GitHub's runner showed: the page is
//!    read with no switch, each of the four lines takes effect, and the
//!    person's window in front, their keyboard and their pointer stay
//!    theirs.
//! 2. On a desktop of offhand's own: the same, then `type` and `key` for
//!    the field. Posted keys go to a page only at an address `open` goes to
//!    unasked, which a file's is not, so they are asked for twice: for the
//!    app's own page, and for a page at an http address of this computer
//!    that the test serves and the app's second button goes to. A start
//!    that lists no window in ten seconds is told with what is seen of it,
//!    and the app is started again with each of `VARIANTS` until one does.
//!    This one is held to no answer: it fails only where it cannot be set
//!    up.
//!
//! Each prints lines that begin with `RAN`, `MEASURED`, `REFUSED` or `NOT
//! VERIFIED`, which say what was asked and what was seen. A thread on the
//! person's desktop reads their window in front, the window with their
//! keyboard and their pointer while the lines run, and what it saw is one
//! more line. The element names are the English ones.

#![cfg(windows)]

#[allow(dead_code)]
mod common;
#[path = "electron/desk.rs"]
mod desk;
#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
#[allow(dead_code)]
mod own_page_site;

use std::time::Duration;

use common::front::{brought_forward, in_front_now};
use common::{desktop, start};
use desk::{Desk, FIELD, acts, electron, opened, stayed};
use offhand_core::config::Watch;
use offhand_core::perception::Role;
use offhand_windows::WindowsPlatform;
use own_desk::in_front;
use own_input_person::watch;

/// The button of the app's page that has it go to the page the test serves,
/// and a field that only that page has.
const WEB: (Role, &str) = (Role::Button, "Web");
const SECOND: (Role, &str) = (Role::TextField, "Second");

/// The switches of each start on the agent's own desktop, in turn, until
/// one lists a window: none, then what takes the drawing away from a
/// process of its own, and what takes away the sandbox, which puts the
/// processes of a page on a desktop that Chromium makes.
const VARIANTS: [&str; 5] = [
    "",
    "--disable-gpu",
    "--disable-gpu --disable-software-rasterizer",
    "--in-process-gpu",
    "--no-sandbox",
];

#[test]
#[ignore = "needs Electron; starts an app built on it and Character Map on the real desktop"]
fn an_electron_app_on_the_persons_desktop_is_read_and_acted_on_behind_another_window() {
    let Some(electron) = electron() else {
        return;
    };
    let (_alone, platform) = desktop();
    let app = opened(
        &electron,
        "winsta0\\default",
        "none",
        platform,
        false,
        &[""],
    );
    let (_app, mut desk) =
        app.expect("the app shows a window and its page is read, with no switch");
    let map = start(&mut desk.platform);
    let came = brought_forward(&mut desk.platform, map.window);
    println!("RAN: Character Map is started and brought in front of the app's window: {came}");
    let watch = watch();
    let took = acts(&mut desk);
    let theirs = stayed("while those lines ran for a window behind another", watch);
    let front = in_front_now(&mut desk.platform, map.window);
    println!("MEASURED: in front after them, with Character Map as the test's own: {front}");
    assert!(
        took,
        "each of `set`, `click`, `toggle` and `select` ran and took effect"
    );
    assert!(
        theirs,
        "the person's window in front, their keyboard and their pointer stayed theirs"
    );
}

/// `type` and `key` for the field of the page that the app shows, which is
/// `of`.
fn keys(desk: &mut Desk, of: &str) {
    let what = format!("`focus` and `type \"ab\"` for the field of {of}");
    if desk.does(&what, "focus {}\ntype \"ab\"", FIELD) {
        let typed = desk.until(|desk| desk.value(FIELD).contains("ab"));
        let holds = desk.value(FIELD);
        println!("MEASURED: read back, the field holds the typed text: {typed} ({holds:?})");
    }
    let what = format!("`focus` and `key end` for the field of {of}");
    if desk.does(&what, "focus {}\nkey end", FIELD) {
        let keyed = desk.until(|desk| desk.line("keys:").contains("End"));
        let keys = desk.line("keys:");
        println!("MEASURED: the page says that it was given the key: {keyed} ({keys:?})");
    }
}

#[test]
#[ignore = "needs Electron; makes a desktop of its own and starts an app built on it there"]
fn an_electron_app_on_a_desktop_of_offhands_own_is_read_acted_on_and_typed_into() {
    let Some(electron) = electron() else {
        return;
    };
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    // `type` and `key` run there only while the person is shown that desktop.
    let shown = platform.show_own_desktop(&Watch::default());
    shown.expect("the watch window is made");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let web = own_page_site::serve_titled("offhand electron");
    let watch = watch();
    let whole = "from before the app was started there until after its last line";
    let Some((app, mut desk)) = opened(&electron, &desktop, &web, platform, true, &VARIANTS) else {
        stayed(whole, watch);
        return;
    };
    acts(&mut desk);
    keys(&mut desk, "the app's own page, a file");
    let goes = "`click` on the button that has the app go to a page at an http address";
    if desk.does(goes, "click {}", WEB) {
        let there = desk.until(|desk| desk.find(SECOND).is_some());
        println!("MEASURED: the page at that address is read in the app's window: {there}");
        keys(&mut desk, "a page at an http address of this computer");
    }
    // The app first, then the desktop it is on.
    drop(app);
    drop(desk);
    stayed(whole, watch);
    let same = in_front() == front;
    println!("MEASURED: the person's window in front is the one it was before all of it: {same}");
}
