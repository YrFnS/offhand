//! Acting on the real desktop. Ignored by default; run by hand with
//! `cargo test -p offhand-windows -- --ignored --nocapture`.
//!
//! Each test starts its own Character Map and acts on that one window
//! (see `common`). None presses "Copy", which would write the clipboard.
//! The element names are the English ones.
//!
//! Taking focus runs only in the window in front; every other action runs
//! behind it too. Whether Character Map gets to the front when it starts
//! is up to Windows, so each test prints which of its halves ran.

#![cfg(windows)]

mod common;

use std::thread::sleep;
use std::time::{Duration, Instant};

use common::{
    CharacterMap, FIELD, act, all, desktop, find, front, in_front, read, start, wait_for, windows,
};
use offhand_core::actions::Direction;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Role, State};
use offhand_core::platform::{ElementAction, ElementHandle, InputEvent, Platform, RawElement};
use offhand_windows::WindowsPlatform;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const ADVANCED: &str = "Advanced view";
/// A window that is going to come to the front does so within this.
const SETTLE: Duration = Duration::from_millis(500);

/// The handle of the foreground window, whoever's it is: only compared.
fn foreground() -> usize {
    // SAFETY: the call takes no argument.
    unsafe { GetForegroundWindow() }.0 as usize
}

/// Acts on an element of a window that is not in front, and fails when the
/// foreground window is another one afterwards.
fn act_behind(
    platform: &mut WindowsPlatform,
    on: &RawElement,
    action: ElementAction,
) -> Result<(), Error> {
    let before = foreground();
    let result = act(platform, on, action);
    sleep(SETTLE);
    assert_eq!(foreground(), before, "the foreground window stays");
    result
}

/// `act_behind` for an action that runs there: all but taking focus.
fn does_behind(platform: &mut WindowsPlatform, on: &RawElement, action: ElementAction) {
    act_behind(platform, on, action).expect("the action runs on a window that is not in front");
}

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

/// Every action on a Character Map that is not in front: taking focus is
/// refused, and each of the others takes effect. The foreground window
/// stays the one it was through all of them.
fn acts_behind(platform: &mut WindowsPlatform, character_map: &CharacterMap) {
    let typed = |root: &RawElement| find(root, Role::TextField, FIELD).value.clone();
    let shown = |item: &&RawElement| item.role == Role::ListItem && item.bounds.is_some();

    let root = read(platform, character_map);
    let select = find(&root, Role::Button, "Select");
    let focus = act_behind(platform, select, ElementAction::Focus);
    let focus = focus.expect_err("taking focus is refused");
    assert_eq!(focus.code, ErrorCode::Unsupported, "{focus}");
    let why = "not in front, and taking focus would bring it to the front";
    assert!(focus.message.contains(why), "{focus}");
    assert_eq!(facts(&read(platform, character_map)), facts(&root));

    let root = read(platform, character_map);
    let field = find(&root, Role::TextField, FIELD);
    does_behind(platform, field, set("offhand"));
    let root = read(platform, character_map);
    assert_eq!(typed(&root).as_deref().map(str::trim_end), Some("offhand"));

    // "Select" adds the chosen character to the field.
    let select = find(&root, Role::Button, "Select");
    does_behind(platform, select, ElementAction::Press);
    let added = wait_for(|| {
        let text = typed(&read(platform, character_map))?;
        (text.trim_end() != "offhand").then_some(text)
    });
    let added = added.expect("pressing Select adds a character to the field");
    assert!(added.contains("offhand"), "{added:?}");

    let root = read(platform, character_map);
    let open = find(&root, Role::Button, "Open");
    does_behind(platform, open, ElementAction::Press);
    let has_list = |root: &RawElement| font_list(root).is_some();
    let root = wait_for(|| Some(read(platform, character_map)).filter(has_list));
    let root = root.expect("the list of fonts opens");
    let list = font_list(&root).expect("the open list of fonts can scroll");
    let top = list.children.iter().find(shown);
    let top = top.expect("the open list shows an item");
    does_behind(platform, list, scroll(Direction::Down, 3));
    let root = read(platform, character_map);
    let list = font_list(&root).expect("the list stays open when it scrolls");
    let moved = list.children.iter().find(|item| item.name == top.name);
    assert_ne!(moved.and_then(|item| item.bounds), top.bounds);

    // No item of the open list is pressed: a press goes through the item's
    // Invoke, which closed the list and brought this window to the front,
    // 5 times of 5.

    // Last: it adds controls to the window.
    let root = read(platform, character_map);
    let advanced = find(&root, Role::CheckBox, ADVANCED);
    assert_eq!(advanced.state.checked, Some(false));
    does_behind(platform, advanced, ElementAction::Press);
    let checked = wait_for(|| {
        let root = read(platform, character_map);
        let checked = find(&root, Role::CheckBox, ADVANCED).state.checked;
        (checked == Some(true)).then_some(())
    });
    assert!(checked.is_some(), "pressing the check box checks it");
}

#[test]
#[ignore = "starts two Character Maps on the real desktop"]
fn acts_behind_the_window_in_front_but_takes_focus_only_in_it() {
    let (_alone, mut platform) = desktop();
    // At most one of the two is in front, so one or both are acted on behind.
    let character_maps = [start(&mut platform), start(&mut platform)];
    // Whichever of the two is going to come to the front is there by now.
    sleep(4 * SETTLE);
    for (number, character_map) in character_maps.iter().enumerate() {
        let before = front(&mut platform);
        if before == Some(character_map.window) {
            let root = read(&mut platform, character_map);
            let select = find(&root, Role::Button, "Select");
            println!("RAN: Character Map {number} is in front, so focus moves inside it");
            act(&mut platform, select, ElementAction::Focus).unwrap();
            let after = read(&mut platform, character_map);
            assert!(find(&after, Role::Button, "Select").state.focused);
        } else {
            let whose =
                if before.is_some_and(|front| character_maps.iter().any(|c| c.window == front)) {
                    "the other Character Map"
                } else {
                    "a window that is not ours"
                };
            println!(
                "RAN: Character Map {number} is not in front ({whose} is), so it is acted on \
                 behind that window, and taking focus is refused"
            );
            acts_behind(&mut platform, character_map);
        }
        assert_eq!(front(&mut platform), before, "the window in front stays");
    }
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
