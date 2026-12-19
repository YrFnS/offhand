//! Acts on elements of stock GTK 3 programs on a real X server, through
//! the accessibility bus of a session of the tests' own. Ignored by
//! default; `platform_tests` says how to run them and what they need.
//! What they hold of the programs is this, and no more:
//! - `gtk3-demo --run=entry_buffer`: two fields that share one text, one
//!   of them a password field, as `platform_element_tests` holds;
//! - `gtk3-demo --run=listbox`: a list of rows, as it holds too, and
//!   that a row can be selected, which a version of the demo that sets
//!   the list's selection mode to none would not allow (the test then
//!   holds that `select` is `unsupported` on a row, and passes);
//! - `gtk3-widget-factory`: what `platform_read_tests` holds of it, an
//!   enabled box, toggle button, entry and slider that are shown, and a
//!   greyed box; and that its slider takes a number in 0 to 100.
//!
//! Each act is a call of the test on the platform, and what it did is read
//! back through the platform again, but for a password field's value,
//! which is never read: a text written through the password field is read
//! in the plain field that shares its buffer.

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Platform, RawElement};

use crate::LinuxPlatform;
use crate::platform_element_tests::grab_focus;
use crate::platform_read_tests::shown;
use crate::platform_tests::{platform, start_with, turn, wait_for, window_manager};
use crate::tree_tests::flat;

const DEMO: &str = "gtk3-demo";
const FACTORY: &str = "gtk3-widget-factory";

fn set(text: &str) -> ElementAction {
    ElementAction::SetValue(text.to_owned())
}

/// What the element reads as once `read` holds of it, or None.
fn becomes(
    platform: &mut LinuxPlatform,
    element: ElementHandle,
    read: impl Fn(&RawElement) -> bool,
) -> Option<RawElement> {
    wait_for(|| platform.element(element).ok().filter(&read))
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display"]
fn a_field_is_written_and_given_the_keyboard_and_a_password_field_is_written_and_never_read() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let _entries = start_with(DEMO, &["--run=entry_buffer"]);
    let (window, tree) = shown(&mut platform, |window| window.title == "Entry Buffer");
    let all = flat(&tree);
    let fields: Vec<&&RawElement> = all
        .iter()
        .filter(|one| one.role == Role::TextField)
        .collect();
    let plain = fields
        .iter()
        .find(|one| !one.state.password && one.value.is_some());
    let plain = plain.expect("a field that shows its text").handle;
    let hidden = fields.iter().find(|one| one.state.password);
    let hidden = hidden.expect("a field that hides it");
    let hide = hidden.handle;
    for field in &fields {
        let can = field.capabilities;
        assert!(can.set_value && can.focus && !can.press && !can.toggle && !can.select);
    }

    // A text written through the password field comes out of the field
    // that shows the buffer, and the password field itself reads no value.
    let secret = "offhand-act-secret";
    platform
        .act(hide, &set(secret))
        .expect("the password field is written");
    let shows = |text: &'static str| move |one: &RawElement| one.value.as_deref() == Some(text);
    assert!(becomes(&mut platform, plain, shows(secret)).is_some());
    let again = platform.element(hide).expect("the password field is read");
    assert!(again.state.password && again.value.is_none());
    assert!(!format!("{again:?}").contains(secret));
    println!("RAN: a text written into the password field shows in its sibling, and it reads none");
    platform
        .act(plain, &set("second"))
        .expect("the field is written");
    assert!(becomes(&mut platform, plain, shows("second")).is_some());
    println!("RAN: SetValue into a field of {DEMO} entry_buffer reads back");

    // The keyboard goes to a field once its window is the active one. The
    // test makes it so itself, as a window manager may not (GrabFocus on a
    // field activates its window).
    grab_focus(&platform, plain);
    let given = wait_for(|| platform.act(hide, &ElementAction::Focus).ok());
    assert!(
        given.is_some(),
        "the active window's field takes the keyboard"
    );
    let found = wait_for(|| {
        let found = platform.focused(window.handle).ok().flatten();
        found.filter(|found| found.bounds == again.bounds)
    });
    assert!(found.is_some(), "the password field has the keyboard");
    println!("RAN: Focus on the password field of {DEMO} entry_buffer gave it the keyboard");

    // A text field offers no other action, and none of these changes it.
    let scroll = ElementAction::Scroll {
        direction: offhand_core::actions::Direction::Down,
        amount: 1,
    };
    for action in [
        ElementAction::Press,
        ElementAction::Toggle,
        ElementAction::Expand,
        ElementAction::Collapse,
        ElementAction::Select,
        scroll,
    ] {
        let refused = platform
            .act(plain, &action)
            .expect_err("a field offers no such action");
        assert_eq!(refused.code, ErrorCode::Unsupported, "{action:?}");
    }
    assert!(becomes(&mut platform, plain, shows("second")).is_some());

    // A new snapshot ends the handles of the one before.
    platform
        .snapshot(window.handle)
        .expect("the window is read again");
    for old in [plain, hide, ElementHandle(u64::MAX)] {
        let stale = platform
            .act(old, &ElementAction::Focus)
            .expect_err("a handle of no snapshot");
        assert_eq!(stale.code, ErrorCode::StaleRef, "{old:?}");
    }
    println!("RAN: act on the handles of an earlier snapshot, and unknown ones, is stale_ref");
}

#[test]
#[ignore = "starts a window manager and two GTK demos on the X display"]
fn a_window_that_is_not_active_keeps_the_keyboard_away_and_a_row_is_selected() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let lists = start_with(DEMO, &["--run=listbox"]);
    let (list, tree) = shown(&mut platform, |window| window.title == "List Box");
    let rows: Vec<RawElement> = flat(&tree).into_iter().cloned().collect();
    let rows: Vec<&RawElement> = rows
        .iter()
        .filter(|one| one.role == Role::ListItem)
        .collect();
    let focusable = flat(&tree).into_iter().find(|one| one.capabilities.focus);
    let focusable = focusable.expect("an element of the list's window that takes the keyboard");

    // A field of a second window takes the keyboard, which makes that window
    // the active one. Whether a window manager activates a window that
    // opens is its own business, so the test does not rely on it.
    let _entries = start_with(DEMO, &["--run=entry_buffer"]);
    let (entry, fields) = shown(&mut platform, |window| window.title == "Entry Buffer");
    let field = flat(&fields)
        .into_iter()
        .find(|one| one.role == Role::TextField && !one.state.password);
    let field = field.expect("a field of the second demo's window").handle;
    grab_focus(&platform, field);
    let has_it = wait_for(|| platform.focused(entry.handle).ok().flatten());
    assert!(
        has_it.is_some(),
        "the field of the second window has the keyboard"
    );

    // Taking focus there would make the list's window the active one.
    let refused = platform.act(focusable.handle, &ElementAction::Focus);
    let refused = refused.expect_err("the list's window is not the active one");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(
        refused.message.contains("not the active one"),
        "{}",
        refused.message
    );
    let kept = platform.focused(entry.handle).ok().flatten();
    assert!(kept.is_some(), "the keyboard is still where it was");
    assert!(
        platform
            .focused(list.handle)
            .expect("the list is read")
            .is_none()
    );
    println!("RAN: Focus in a window that is not active is unsupported and moves nothing");

    // A row is selected by its list, which needs no keyboard. Whether the
    // demo's list lets a row be selected is the demo's own (a selection mode
    // of none does not): then the row has no `select`, and `select` on it is
    // `unsupported`, which is held here as it is.
    match rows.iter().find(|one| one.capabilities.select) {
        Some(row) => {
            platform
                .act(row.handle, &ElementAction::Select)
                .expect("the row is selected");
            let picked = |one: &RawElement| one.state.selected == Some(true);
            assert!(becomes(&mut platform, row.handle, picked).is_some());
            assert!(platform.focused(entry.handle).ok().flatten().is_some());
            println!("RAN: Select on a row of {DEMO} listbox selected it; the keyboard stayed");
        }
        None => {
            let row = rows.first().expect("the list has rows");
            let refused = platform
                .act(row.handle, &ElementAction::Select)
                .expect_err("no row can be selected");
            assert_eq!(refused.code, ErrorCode::Unsupported);
            println!(
                "RAN: the rows of {DEMO} listbox cannot be selected, and Select is unsupported"
            );
        }
    }

    // The app ends and takes its window with it.
    let handle = focusable.handle;
    drop(lists);
    let closed = wait_for(|| {
        let listed = platform.windows().ok()?;
        (!listed.iter().any(|window| window.handle == list.handle)).then_some(())
    });
    assert!(closed.is_some(), "the closed window is still listed");
    let gone = platform
        .act(handle, &ElementAction::Press)
        .expect_err("its window is gone");
    assert_eq!(gone.code, ErrorCode::StaleRef, "{gone:?}");
    println!("RAN: once its window is closed, act on an element of it is stale_ref");
}

#[test]
#[ignore = "starts a window manager and the GTK widget factory on the X display"]
fn a_box_a_toggle_button_a_field_and_a_slider_take_their_actions_and_a_greyed_box_does_not() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let _factory = start_with(FACTORY, &[]);
    let (_, tree) = shown(&mut platform, |window| window.app == FACTORY);
    let all = flat(&tree);
    let shown_one = |role, name: &str, enabled, checked| {
        let is = |one: &&&RawElement| {
            let state = one.state;
            (one.role, one.name.as_str()) == (role, name)
                && one.bounds.is_some()
                && (state.enabled, state.checked) == (enabled, checked)
        };
        all.iter().find(is).map(|one| one.handle)
    };
    let boxed = shown_one(Role::CheckBox, "checkbutton", true, Some(false));
    let boxed = boxed.expect("a shown box that is on and not checked");
    let toggle = shown_one(Role::Button, "togglebutton", true, Some(false));
    let toggle = toggle.expect("a shown toggle button that is not pressed");
    let greyed = shown_one(Role::CheckBox, "checkbutton", false, Some(false));
    let greyed = greyed.expect("a shown box that is greyed and not checked");
    let checked = |one: &RawElement| one.state.checked == Some(true);

    platform
        .act(boxed, &ElementAction::Toggle)
        .expect("the box is toggled");
    assert!(becomes(&mut platform, boxed, checked).is_some());
    platform
        .act(boxed, &ElementAction::Press)
        .expect("a press flips a box too");
    let unchecked = |one: &RawElement| one.state.checked == Some(false);
    assert!(becomes(&mut platform, boxed, unchecked).is_some());
    platform
        .act(toggle, &ElementAction::Press)
        .expect("the toggle button is pressed");
    assert!(becomes(&mut platform, toggle, checked).is_some());
    println!("RAN: Toggle and Press on {FACTORY}'s box and toggle button flipped them");

    let refused = platform
        .act(greyed, &ElementAction::Toggle)
        .expect_err("a greyed box");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("disabled"), "{}", refused.message);
    assert!(becomes(&mut platform, greyed, unchecked).is_some());
    println!("RAN: Toggle on a greyed box was unsupported and left it as it was");

    let field = all
        .iter()
        .find(|one| one.value.as_deref() == Some("entry") && one.state.enabled);
    let field = field.expect("an entry that holds `entry`").handle;
    platform
        .act(field, &set("changed"))
        .expect("the field is written");
    let says = |one: &RawElement| one.value.as_deref() == Some("changed");
    assert!(becomes(&mut platform, field, says).is_some());
    let slider = all
        .iter()
        .find(|one| one.role == Role::Slider && one.value.as_deref() == Some("50"));
    let slider = slider.expect("a slider at 50").handle;
    platform.act(slider, &set("40")).expect("the slider is set");
    let at_forty = |one: &RawElement| one.value.as_deref() == Some("40");
    assert!(becomes(&mut platform, slider, at_forty).is_some());
    println!("RAN: SetValue on {FACTORY}'s entry and slider read back");
}
