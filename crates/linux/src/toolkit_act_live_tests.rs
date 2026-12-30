//! Acts on the Qt, the Swing and the GTK 4 sample of `toolkit_live_tests`,
//! and types into the field of the first two, on a real X server. Runs to
//! write the result down by: they print what came, and hold of what a
//! toolkit does with an action or with a key only what is said below.
//! Ignored by default; `platform_tests` says how to run them, and
//! `toolkit_live_tests` what each sample needs.
//!
//! What a line they print begins with:
//! - `RAN`: an action that was answered as done and that the next read of
//!   the window shows, or one that was refused, with the reason; a typed
//!   text that the field then holds, each character in its place.
//! - `MEASURED`: an action answered as done that no read of the window
//!   shows, or a typed text that the field does not hold as typed.
//! - `NOT VERIFIED`: what could not be tried, with the window's elements.
//!
//! The actions are the three that background mode does through
//! accessibility calls for a `click`, a `set` and a `toggle` line: a press
//! of the button `Press`, which makes the sample write `pressed` into its
//! field, a text set in the field, and a toggle of the checked box `Agree`.
//! Each is done on a read of its own. In the GTK 4 sample the press and the
//! set are held: both showed in the next read when they were first run. Its
//! box is not: GTK 4 gives a check box no action to call.
//!
//! Typing is drive mode's: a click of the real pointer at the middle of the
//! field, then one event for each character, with the pauses a new platform
//! has. It posts real input, so it runs only where `OFFHAND_REQUIRE_DISPLAY`
//! says the display is a virtual one. One thing of it is held: a text that
//! arrived whole stands after the text the field had. Qt once took the one
//! click for two, which selects the old text, and the typed one took its
//! place (`drive.button_down_millis`). The GTK 4 sample is not typed into: its elements
//! are read with no place (`frame`), so there is no point to click.

use offhand_core::actions::Button;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, InputEvent, Platform, RawElement, Window};

use crate::LinuxPlatform;
use crate::platform_tests::{platform, turn, wait_for, window_manager};
use crate::toolkit_live_tests::{Kit, gtk4, opened, qt, swing};
use crate::tree_tests::flat;
use crate::typing_live_tests::{kept, skipped};

/// The text a `set` writes.
const SET: &str = "written by set";
/// The text that is typed: letters and marks that need Shift, digits, and
/// two letters that no key of the server's layout gives, a Latin one and an
/// Arabic one.
const TEXT: &str = "Hello, World! 2+2=4? é ع";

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

/// The field of a read: the first element that takes a text.
fn field(tree: &RawElement) -> Option<&RawElement> {
    flat(tree)
        .into_iter()
        .find(|one| one.role == Role::TextField)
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
    /// what came of it in the sample of `kit`. Whether a read of the window
    /// afterwards shows it.
    fn run(&self, platform: &mut LinuxPlatform, kit: &str, window: &Window) -> bool {
        let what = self.what;
        let tree = match platform.snapshot(window.handle) {
            Ok(tree) => tree,
            Err(refused) => {
                println!("NOT VERIFIED: {kit}: {what}: the read before it is refused: {refused}");
                return false;
            }
        };
        let Some(on) = flat(&tree).into_iter().find(|one| (self.on)(one)) else {
            println!(
                "NOT VERIFIED: {kit}: {what}: the window has no such element: {}",
                listed(&tree)
            );
            return false;
        };
        if let Err(refused) = platform.act(on.handle, &self.action) {
            println!(
                "RAN: {kit}: {what} is refused ({:?}): {refused}",
                refused.code
            );
            return false;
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
            return true;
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
        false
    }
}

/// Starts the sample `kit` and does the three actions in its window. The
/// first `held` of them have to show in a read afterwards.
fn acted(kit: Option<Kit>, held: usize) {
    let Some(mut kit) = kit else {
        return;
    };
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let Some((_sample, window, _)) = opened(&mut platform, &mut kit) else {
        assert_eq!(held, 0, "{}: its window is listed", kit.name);
        return;
    };
    for (nth, act) in acts().iter().enumerate() {
        let worked = act.run(&mut platform, kit.name, &window);
        assert!(worked || nth >= held, "{}: {} worked", kit.name, act.what);
    }
}

/// Starts the sample `kit`, clicks its field, types `TEXT` and prints what
/// the field then holds.
fn typed(kit: Option<Kit>) {
    if skipped("typing into a field of another toolkit") {
        return;
    }
    let Some(mut kit) = kit else {
        return;
    };
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let Some((sample, window, read)) = opened(&mut platform, &mut kit) else {
        return;
    };
    let name = kit.name;
    let tree = match read {
        Ok(tree) => tree,
        Err(refused) => {
            println!("NOT VERIFIED: {name}: typing: the read of the window is refused: {refused}");
            return;
        }
    };
    let placed = field(&tree).and_then(|one| one.bounds.map(|place| (place, one.value.clone())));
    let Some((place, before)) = placed else {
        println!(
            "NOT VERIFIED: {name}: typing: the window has no field with a place: {}",
            listed(&tree)
        );
        return;
    };

    // As a `click` line of drive mode does it: the real pointer, at the
    // middle of the element.
    let x = place.x + i32::try_from(place.width / 2).expect("a width of a screen");
    let y = place.y + i32::try_from(place.height / 2).expect("a height of a screen");
    for event in [
        InputEvent::PointerMove { x, y },
        InputEvent::ButtonDown(Button::Left),
        InputEvent::ButtonUp(Button::Left),
    ] {
        platform.input(&event).expect("this X server takes a click");
    }
    // Core reads where the keyboard is before a `type` line, and so does
    // this: the click has been taken by then.
    let on_field = |platform: &mut LinuxPlatform| {
        let has = platform.focused(window.handle).ok().flatten();
        has.filter(|one| one.role == Role::TextField)
    };
    if wait_for(|| on_field(&mut platform)).is_some() {
        println!(
            "RAN: {name}: a click at the middle of the field put the keyboard on it, as the \
             read of the window's keyboard says"
        );
    } else {
        let says = platform.focused(window.handle);
        let says = says.map(|one| one.map(|one| (one.role, one.name)));
        println!(
            "MEASURED: {name}: after a click at {x},{y}, the middle of the field, the read of \
             the window's keyboard names no field: {says:?}; the text is typed all the same"
        );
    }
    let seen = sample.seen();
    if !seen.is_empty() {
        println!(
            "MEASURED: {name}: what the field saw up to here, in its order, a press with \
             the server's time of it, each with what was selected in it then: {seen:?}"
        );
    }

    let mut posted = String::new();
    for c in TEXT.chars() {
        if let Err(refused) = platform.input(&InputEvent::Text(c.to_string())) {
            println!(
                "RAN: {name}: typing {c:?} is refused ({:?}), and nothing after it is typed: \
                 {refused}",
                refused.code
            );
            break;
        }
        posted.push(c);
    }
    if posted.is_empty() {
        return;
    }
    let holds = |platform: &mut LinuxPlatform| {
        let tree = platform.snapshot(window.handle).ok()?;
        field(&tree)?.value.clone()
    };
    let whole = wait_for(|| holds(&mut platform).filter(|held| held.contains(posted.as_str())));
    let arrived = whole.is_some();
    let held = whole.or_else(|| holds(&mut platform));
    if arrived {
        println!(
            "RAN: {name}: typed {posted:?} into the field that held {before:?}, and each \
             character arrived, in order: the field holds {held:?}"
        );
        // One click puts the caret after the old text and selects nothing.
        // A click the app took for two selected the word, and the typed
        // text took its place (`drive.button_down_millis`).
        let old = before.as_deref().unwrap_or_default();
        assert_eq!(
            held.as_deref(),
            Some(format!("{old}{posted}").as_str()),
            "{name}: the typed text comes after the old one; the field saw {:?}",
            sample.seen()
        );
    } else {
        let has = held.as_deref().unwrap_or_default();
        let lost: String = posted.chars().filter(|c| !has.contains(*c)).collect();
        println!(
            "MEASURED: {name}: typed {posted:?} into the field that held {before:?}, and the \
             field does not hold it as typed: it holds {held:?}; of the typed characters it \
             has none of {lost:?}"
        );
    }
}

#[test]
#[ignore = "starts a window manager and a Qt app on the X display"]
fn a_click_a_set_and_a_toggle_in_a_qt_window_are_tried_and_what_came_is_printed() {
    acted(qt(), 0);
}

#[test]
#[ignore = "starts a window manager and a Java Swing app on the X display"]
fn a_click_a_set_and_a_toggle_in_a_swing_window_are_tried_and_what_came_is_printed() {
    acted(swing(), 0);
}

#[test]
#[ignore = "starts a window manager and a GTK 4 app on the X display"]
fn a_click_and_a_set_in_a_gtk4_window_work_and_a_toggle_is_tried() {
    // The click and the set, the first two.
    acted(gtk4(), 2);
}

#[test]
#[ignore = "starts a window manager and a Qt app on the X display, and types into it"]
fn a_text_typed_into_the_field_of_a_qt_window_is_read_back_and_printed() {
    typed(qt());
}

#[test]
#[ignore = "starts a window manager and a Java Swing app on the X display, and types into it"]
fn a_text_typed_into_the_field_of_a_swing_window_is_read_back_and_printed() {
    typed(swing());
}
