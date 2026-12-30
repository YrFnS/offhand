//! Acts on the Qt and the Swing sample of `toolkit_live_tests`, on a real X
//! server. Runs to write the result down by: they hold nothing of what a
//! toolkit does with an action, and print what came. Ignored by default;
//! `platform_tests` says how to run them, and `toolkit_live_tests` what each
//! sample needs.
//!
//! What a line they print begins with:
//! - `RAN`: an action that was answered as done and that the next read of
//!   the window shows, or one that was refused, with the reason.
//! - `MEASURED`: an action answered as done that no read of the window
//!   shows.
//! - `NOT VERIFIED`: what could not be tried, with the window's elements.
//!
//! The actions are the three that background mode does through
//! accessibility calls for a `click`, a `set` and a `toggle` line: a press
//! of the button `Press`, which makes the sample write `pressed` into its
//! field, a text set in the field, and a toggle of the checked box `Agree`.
//! Each is done on a read of its own.

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, Window};

use crate::LinuxPlatform;
use crate::platform_tests::{platform, turn, wait_for, window_manager};
use crate::toolkit_live_tests::{Kit, opened, qt, swing};
use crate::tree_tests::flat;

/// The text a `set` writes.
const SET: &str = "written by set";

/// The elements of a read, each by its role, its name, what it holds and
/// whether it is checked.
fn listed(tree: &RawElement) -> String {
    let one = |one: &&RawElement| {
        let checked = one.state.checked;
        format!(
            "{:?} {:?} holds {:?} checked {checked:?}",
            one.role, one.name, one.value
        )
    };
    flat(tree).iter().map(one).collect::<Vec<_>>().join("; ")
}

/// One action of a run.
struct Act {
    /// What it is called in the lines printed: the line of the grammar and
    /// the element.
    what: &'static str,
    action: ElementAction,
    /// Whether an element is the one it is done to.
    on: fn(&RawElement) -> bool,
    /// Whether an element of a later read shows that it was done.
    shows: fn(&RawElement) -> bool,
    /// What that read then shows, in words.
    then: &'static str,
}

fn acts() -> [Act; 3] {
    [
        Act {
            what: "click on the button Press",
            action: ElementAction::Press,
            on: |one| one.role == Role::Button && one.name == "Press",
            shows: |one| one.value.as_deref() == Some("pressed"),
            then: "the field holds `pressed`, which a press makes the sample write",
        },
        Act {
            what: "set on the field",
            action: ElementAction::SetValue(SET.to_owned()),
            on: |one| one.role == Role::TextField,
            shows: |one| one.value.as_deref() == Some(SET),
            then: "the field holds the text that was set",
        },
        Act {
            what: "toggle on the checked box Agree",
            action: ElementAction::Toggle,
            on: |one| one.role == Role::CheckBox && one.name == "Agree",
            shows: |one| one.role == Role::CheckBox && one.state.checked == Some(false),
            then: "the box is not checked",
        },
    ]
}

impl Act {
    /// Does the action on its element of a new read of `window`, and prints
    /// what came of it in the sample of `kit`.
    fn run(&self, platform: &mut LinuxPlatform, kit: &str, window: &Window) {
        let what = self.what;
        let tree = match platform.snapshot(window.handle) {
            Ok(tree) => tree,
            Err(refused) => {
                println!("NOT VERIFIED: {kit}: {what}: the read before it is refused: {refused}");
                return;
            }
        };
        let Some(on) = flat(&tree).into_iter().find(|one| (self.on)(one)) else {
            println!(
                "NOT VERIFIED: {kit}: {what}: the window has no such element: {}",
                listed(&tree)
            );
            return;
        };
        if let Err(refused) = platform.act(on.handle, &self.action) {
            println!(
                "RAN: {kit}: {what} is refused ({:?}): {refused}",
                refused.code
            );
            return;
        }
        // An app answers before its window shows what it did: the window is
        // read again until it does, and the last read is the one told.
        let mut last = None;
        let worked = wait_for(|| {
            let read = platform.snapshot(window.handle);
            let shows = |read: &RawElement| flat(read).into_iter().any(self.shows);
            let shows = read.as_ref().is_ok_and(shows);
            last = Some(read);
            shows.then_some(())
        });
        let read = last.expect("the window was read once at least");
        if worked.is_some() {
            let then = self.then;
            println!("RAN: {kit}: {what} worked: in the window read afterwards {then}");
            return;
        }
        match read {
            Ok(read) => println!(
                "MEASURED: {kit}: {what} was answered as done, and no read of the window \
                 afterwards shows it; the last: {}",
                listed(&read)
            ),
            Err(refused) => println!(
                "MEASURED: {kit}: {what} was answered as done, and the read of the window \
                 afterwards is refused: {refused}"
            ),
        }
    }
}

/// Starts the sample `kit` and does the three actions in its window.
fn acted(kit: Option<Kit>) {
    let Some(mut kit) = kit else {
        return;
    };
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let Some((_sample, window, _)) = opened(&mut platform, &mut kit) else {
        return;
    };
    for act in acts() {
        act.run(&mut platform, kit.name, &window);
    }
}

#[test]
#[ignore = "starts a window manager and a Qt app on the X display"]
fn a_click_a_set_and_a_toggle_in_a_qt_window_are_tried_and_what_came_is_printed() {
    acted(qt());
}

#[test]
#[ignore = "starts a window manager and a Java Swing app on the X display"]
fn a_click_a_set_and_a_toggle_in_a_swing_window_are_tried_and_what_came_is_printed() {
    acted(swing());
}
