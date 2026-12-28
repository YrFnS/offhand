//! Whether a background `focus` on a text field takes the X primary
//! selection: a run for the owner to decide by, which holds nothing of what
//! it finds. Ignored by default; `platform_tests` says how to run it and
//! what it needs. Of `gtk3-demo --run=entry_buffer` it holds what
//! `platform_act_tests` holds: a field that shows its text and a password
//! field beside it.
//!
//! The selection is known by its owner. A window of the test's own takes
//! PRIMARY, and after the focus the X server is asked whose it is: a
//! selection has one owner, so another owner is another selection.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform};
use x11rb::CURRENT_TIME;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

use crate::capture_tests::done;
use crate::platform_element_tests::grab_focus;
use crate::platform_read_tests::shown;
use crate::platform_tests::{PATIENCE, platform, start_with, turn, wait_for, window_manager};
use crate::tree_tests::flat;
use crate::window_control_tests::made;
use crate::x11::Desktop;

/// How long the app is given to take the selection after a call.
const SETTLE: Duration = Duration::from_secs(3);

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display"]
fn a_background_focus_on_a_field_with_text_is_run_and_the_primary_selection_is_printed() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let _entries = start_with("gtk3-demo", &["--run=entry_buffer"]);
    let (_, tree) = shown(&mut platform, |window| window.title == "Entry Buffer");
    let all = flat(&tree);
    let field = |hidden: bool| {
        let mut fields = all.iter().filter(|one| one.role == Role::TextField);
        let found = fields.find(|one| one.state.password == hidden);
        found.expect("the demo's two fields").handle
    };
    let (plain, hide) = (field(false), field(true));
    let text = ElementAction::SetValue("offhand primary".to_owned());
    platform.act(plain, &text).expect("the field is written");
    // `focus` is refused unless the window is the active one. The test makes
    // it so itself, with the keyboard on the other field.
    grab_focus(&platform, hide);

    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let (conn, primary) = (own.conn(), AtomEnum::PRIMARY.into());
    let mine = made(&own, 0);
    let owner = || {
        let asked = conn.get_selection_owner(primary).expect("asked");
        asked.reply().expect("the server names the owner").owner
    };
    // The app may take the selection for the other field a moment after it
    // answered, so it is taken until it is kept.
    let kept = wait_for(|| {
        done(conn.set_selection_owner(mine, primary, CURRENT_TIME));
        sleep(Duration::from_millis(500));
        (owner() == mine).then_some(())
    });
    kept.expect("the test's window owns the primary selection");

    let given = wait_for(|| platform.act(plain, &ElementAction::Focus).ok());
    given.expect("the active window's field takes the keyboard");
    let deadline = Instant::now() + SETTLE;
    while owner() == mine && Instant::now() < deadline {
        sleep(Duration::from_millis(100));
    }
    let now = owner();
    let found = if now == mine {
        format!("did NOT change the primary selection in {SETTLE:?}: the test's window has it")
    } else {
        format!("CHANGED the primary selection: its owner went from {mine:#x} to {now:#x}")
    };
    println!("RAN: a background focus on a GTK 3 field that holds text {found}");
}
