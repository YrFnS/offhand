//! Acting on the real desktop. Ignored by default; run by hand with
//! `cargo test -p offhand-windows -- --ignored --nocapture`.
//!
//! Each test starts its own Character Map and acts on that one window
//! (see `common`). None presses "Copy", which would write the clipboard.
//! The element names are the English ones.
//!
//! Taking focus and pressing an item of a list run only in the window in
//! front; every other action here runs behind it too (see `act_behind`).
//! Whether Character Map gets to the front when it starts is up to
//! Windows, so each test prints which of its halves ran.

#![cfg(windows)]

mod act_behind;
mod common;

use std::time::Instant;

use common::{FIELD, act, all, desktop, find, front, in_front, read, start, wait_for, windows};
use offhand_core::actions::Direction;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Role, State};
use offhand_core::platform::{ElementAction, ElementHandle, InputEvent, Platform, RawElement};
use offhand_windows::WindowsPlatform;

const ADVANCED: &str = "Advanced view";

/// The open list of fonts, which can scroll.
fn font_list(root: &RawElement) -> Option<&RawElement> {
    let scrolls = |element: &&RawElement| element.role == Role::List && element.capabilities.scroll;
    all(root).into_iter().find(scrolls)
}

fn scroll(direction: Direction, amount: u32) -> ElementAction {
    ElementAction::Scroll { direction, amount }
}

fn set(text: &str) -> ElementAction {
    ElementAction::SetValue(text.to_owned())
}

fn refused(result: Result<(), Error>) -> ErrorCode {
    result.expect_err("the action is refused").code
}

/// What can be seen of every element: its name, value and state.
fn facts(root: &RawElement) -> Vec<(String, Option<String>, State)> {
    let fact = |e: &&RawElement| (e.name.clone(), e.value.clone(), e.state);
    all(root).iter().map(fact).collect()
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn sets_the_value_of_a_text_field() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    if !in_front(&mut platform, &character_map, "setting a value") {
        return;
    }
    let before = read(&mut platform, &character_map);
    let field = find(&before, Role::TextField, FIELD);
    assert!(field.capabilities.set_value);

    act(&mut platform, field, set("offhand")).unwrap();

    let after = read(&mut platform, &character_map);
    let value = find(&after, Role::TextField, FIELD).value.as_deref();
    assert_eq!(value.map(str::trim_end), Some("offhand"));
    assert_eq!(front(&mut platform), Some(character_map.window));
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn presses_a_button_and_a_check_box() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    if !in_front(&mut platform, &character_map, "pressing") {
        return;
    }
    let before = read(&mut platform, &character_map);
    let typed = |root: &RawElement| find(root, Role::TextField, FIELD).value.clone();
    assert!(!find(&before, Role::Button, "Copy").state.enabled);
    let advanced = find(&before, Role::CheckBox, ADVANCED);
    assert_eq!(advanced.state.checked, Some(false));

    // "Select" puts the chosen character in the field, which enables "Copy".
    let select = find(&before, Role::Button, "Select");
    act(&mut platform, select, ElementAction::Press).unwrap();
    act(&mut platform, advanced, ElementAction::Press).unwrap();

    let after = wait_for(|| {
        let root = read(&mut platform, &character_map);
        let copy = find(&root, Role::Button, "Copy").state.enabled;
        copy.then_some(root)
    });
    let after = after.expect("pressing Select enables Copy");
    assert_ne!(typed(&after), typed(&before));
    let advanced = find(&after, Role::CheckBox, ADVANCED);
    assert_eq!(advanced.state.checked, Some(true));
    assert_eq!(front(&mut platform), Some(character_map.window));
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn scrolls_a_list_and_selects_an_item() {
    let (_alone, mut platform) = desktop();
    // A Character Map of its own for each half, so that neither starts
    // from the list the other left open or closed.
    let with_open_list = |platform: &mut WindowsPlatform, half: &str| {
        let character_map = start(platform);
        if !in_front(platform, &character_map, half) {
            return None;
        }
        let closed = read(platform, &character_map);
        let open = find(&closed, Role::Button, "Open");
        act(platform, open, ElementAction::Press).unwrap();
        let has_list = |root: &RawElement| font_list(root).is_some();
        let open = wait_for(|| Some(read(platform, &character_map)).filter(has_list));
        Some((
            character_map,
            open.expect("the open list of fonts can scroll"),
        ))
    };
    let shown = |item: &&RawElement| item.role == Role::ListItem && item.bounds.is_some();

    let Some((character_map, open)) = with_open_list(&mut platform, "scrolling a list") else {
        return;
    };
    let list = font_list(&open).unwrap();
    let sideways = act(&mut platform, list, scroll(Direction::Left, 3));
    assert_eq!(refused(sideways), ErrorCode::Unsupported);
    let top = list.children.iter().find(shown).unwrap();
    act(&mut platform, list, scroll(Direction::Down, 3)).unwrap();
    let scrolled = read(&mut platform, &character_map);
    match font_list(&scrolled) {
        Some(_) => assert_ne!(
            find(&scrolled, Role::ListItem, &top.name).bounds,
            top.bounds
        ),
        // Seen while UI Automation's `AutoSetFocus` setting was on: it moved
        // the keyboard into the list to scroll it, and the list of a combo
        // box closes when that happens. With the setting off it stayed open.
        None => println!("the list closed when it scrolled, so its new place cannot be read"),
    }

    drop(character_map);
    let Some((character_map, open)) = with_open_list(&mut platform, "selecting a list item") else {
        return;
    };
    let unselected = |item: &&RawElement| shown(item) && item.state.selected == Some(false);
    let items = &font_list(&open).unwrap().children;
    let other = items.iter().find(unselected).unwrap();
    assert!(other.capabilities.press);
    act(&mut platform, other, ElementAction::Press).unwrap();
    let font = wait_for(|| {
        let root = read(&mut platform, &character_map);
        let font = find(&root, Role::ComboBox, "Font :").value.clone();
        font.filter(|font| *font == other.name)
    });
    assert_eq!(font.as_deref(), Some(other.name.as_str()));
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn a_handle_outlives_neither_its_snapshot_nor_its_element() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let older = read(&mut platform, &character_map);
    let mut latest = read(&mut platform, &character_map);
    let advanced = |root: &RawElement| find(root, Role::CheckBox, ADVANCED).clone();

    let stale = act(&mut platform, &advanced(&older), ElementAction::Press);
    assert_eq!(refused(stale), ErrorCode::StaleRef);
    let unknown = platform.act(ElementHandle(u64::MAX), &ElementAction::Press);
    assert_eq!(refused(unknown), ErrorCode::StaleRef);
    if in_front(
        &mut platform,
        &character_map,
        "pressing with the newer handle",
    ) {
        // The stale press did nothing, and the newer handle still works.
        act(&mut platform, &advanced(&latest), ElementAction::Press).unwrap();
        latest = read(&mut platform, &character_map);
        assert_eq!(advanced(&latest).state.checked, Some(true));
    }

    // The window closes while its latest handles are still kept.
    let window = character_map.window;
    drop(character_map);
    let closed =
        |platform: &mut WindowsPlatform| windows(platform).iter().all(|w| w.handle != window);
    wait_for(|| closed(&mut platform).then_some(())).expect("the window closes with its process");
    let gone = act(&mut platform, &advanced(&latest), ElementAction::Press);
    assert_eq!(refused(gone), ErrorCode::StaleRef);
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn refuses_what_an_element_cannot_do() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let typed = platform.input(&InputEvent::Text("x".to_owned()));
    assert_eq!(refused(typed), ErrorCode::Unsupported);
    if !in_front(
        &mut platform,
        &character_map,
        "what an element in front cannot do",
    ) {
        return;
    }
    let root = read(&mut platform, &character_map);
    let select = find(&root, Role::Button, "Select");
    let field = find(&root, Role::TextField, FIELD);
    let label = find(&root, Role::Text, FIELD);
    // Not "Copy": the title bar's button of a window that cannot grow.
    let disabled = |e: &&RawElement| e.role == Role::Button && !e.state.enabled && e.name != "Copy";
    let disabled = all(&root).into_iter().find(disabled);
    let disabled = disabled.expect("Character Map cannot be maximised");

    let refusals = [
        act(&mut platform, &root, ElementAction::Press),
        act(&mut platform, disabled, ElementAction::Press),
        act(&mut platform, select, set("x")),
        act(&mut platform, field, scroll(Direction::Down, 1)),
        act(&mut platform, label, ElementAction::Focus),
    ];
    for refusal in refusals {
        let error = refusal.expect_err("the action is refused");
        assert_eq!(error.code, ErrorCode::Unsupported, "{error}");
        assert!(!error.message.contains("not in front"), "{error}");
        println!("  {error}");
    }
    // Nothing happened: the same elements, in the same state.
    assert_eq!(facts(&read(&mut platform, &character_map)), facts(&root));
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn times_a_snapshot_and_places_the_window() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let mut times = Vec::new();
    for _ in 0..21 {
        let started = Instant::now();
        read(&mut platform, &character_map);
        times.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let first = times.remove(0);
    times.sort_by(f64::total_cmp);
    println!(
        "snapshot: first {first:.1} ms, then fastest {:.1} ms, middle {:.1} ms, slowest {:.1} ms",
        times[0], times[10], times[19]
    );

    // The window and its root element are one rectangle, so both are in
    // the same pixels.
    let listed = windows(&mut platform);
    let window = listed.iter().find(|w| w.handle == character_map.window);
    let root = read(&mut platform, &character_map);
    assert_eq!(root.bounds, window.map(|window| window.bounds));
}
