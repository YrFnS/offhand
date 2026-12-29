//! Acting on a Character Map that is not in front, which must leave the
//! foreground window the one it was. Part of the `act` tests.
//!
//! The last test changes what is checked, expanded and selected, in front
//! or behind, as Windows left each Character Map.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::actions::Direction;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement};
use offhand_windows::WindowsPlatform;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::common::{CharacterMap, FIELD, act, desktop, find, front, read, start, wait_for};
use crate::{ADVANCED, facts, font_list, scroll, set};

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

/// Every action on a Character Map that is not in front: taking focus and
/// pressing an item of the open list are refused, and each of the others
/// takes effect. The foreground window stays the one it was through all
/// of them.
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

    // A press of an item would go through its Invoke, which closed the list
    // and brought this window to the front, 5 times of 5: it is refused.
    let unselected = |item: &&RawElement| shown(item) && item.state.selected == Some(false);
    let item = list.children.iter().find(unselected);
    let item = item.expect("the open list shows an item that is not selected");
    let press = act_behind(platform, item, ElementAction::Press);
    let press = press.expect_err("pressing an item of the list is refused");
    assert_eq!(press.code, ErrorCode::Unsupported, "{press}");
    let why = "would bring its window forward";
    assert!(press.message.contains(why), "{press}");
    // The list is still open, with the same item selected.
    let after = read(platform, character_map);
    assert!(font_list(&after).is_some(), "the list stays open");
    assert_eq!(facts(&after), facts(&root));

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

/// Acts on an element of `character_map`, wherever that window is, and
/// fails when the action brought that window to the front. Unlike
/// `act_behind` it lets the foreground go from one window that is not ours
/// to another, which a person at work on the desktop does all the time.
fn does_and_stays_behind(
    platform: &mut WindowsPlatform,
    character_map: &CharacterMap,
    on: &RawElement,
    action: ElementAction,
) {
    let before = foreground();
    let what = format!("{action:?} on {:?} {:?}", on.role, on.name);
    act(platform, on, action).unwrap_or_else(|error| panic!("{what} runs: {error}"));
    sleep(SETTLE);
    let (after, ours) = (foreground(), character_map.window.0 as usize);
    assert!(
        before == ours || after != ours,
        "{what} brought its window ({ours:#x}) to the front, where {before:#x} was"
    );
}

/// Toggle, Expand, Select and Collapse on one Character Map, wherever it
/// is: each takes effect, and none brings the window to the front.
fn changes_state(platform: &mut WindowsPlatform, character_map: &CharacterMap) {
    let font = |root: &RawElement| find(root, Role::ComboBox, "Font :").clone();
    let advanced = |root: &RawElement| find(root, Role::CheckBox, ADVANCED).clone();
    // Reads the window until `state` of the element `of` finds in it is
    // `wanted`. A failure says what the last read found there.
    let becomes = |platform: &mut WindowsPlatform,
                   of: &dyn Fn(&RawElement) -> Option<RawElement>,
                   state: fn(&RawElement) -> Option<bool>,
                   wanted: bool| {
        let mut last = None;
        let read = wait_for(|| {
            let root = read(platform, character_map);
            last = of(&root);
            (last.as_ref().and_then(state) == Some(wanted)).then_some(root)
        });
        read.unwrap_or_else(|| {
            let last = last.map_or_else(
                || "found no such element".to_owned(),
                |last| {
                    format!(
                        "found {:?} {:?} with {:?}",
                        last.role, last.name, last.state
                    )
                },
            );
            panic!("the state read is {wanted} after the action: the last read {last}")
        })
    };
    let expanded: fn(&RawElement) -> Option<bool> = |element| element.state.expanded;
    let checked: fn(&RawElement) -> Option<bool> = |element| element.state.checked;
    let does = |platform: &mut WindowsPlatform, on: &RawElement, action| {
        does_and_stays_behind(platform, character_map, on, action);
    };

    let root = read(platform, character_map);
    let combo = font(&root);
    assert!(combo.capabilities.expand, "{combo:?}");
    assert_eq!(combo.state.expanded, Some(false));
    does(platform, &combo, ElementAction::Expand);
    let root = becomes(platform, &|root| Some(font(root)), expanded, true);

    let shown = |item: &&RawElement| {
        item.role == Role::ListItem && item.bounds.is_some() && item.state.selected == Some(false)
    };
    let list = font_list(&root).expect("the expanded combo box shows its list");
    let item = list.children.iter().find(shown);
    let item = item.expect("the list shows an item that is not selected");
    // The list is on top of the window and a part of it, so drive mode clicks
    // an item where it shows.
    if let (Some(all), Some(at)) = (list.bounds, item.bounds) {
        let middle = |start: i32, size: u32| start + i32::try_from(size / 2).unwrap_or(0);
        let (x, y) = (middle(at.x, at.width), middle(at.y, at.height));
        let (shows, popup) = (
            platform.shows_at(character_map.window, x, y),
            platform.popup_at(character_map.window, x, y),
        );
        crate::common::probe::step(&format!(
            "the list is at {all:?}, its item at {at:?}; at {x},{y} shows_at {shows:?}, \
             popup_at {popup:?}"
        ));
        if all.holds(x, y) {
            assert_eq!(platform.shows_at(character_map.window, x, y), Ok(false));
            assert_eq!(platform.popup_at(character_map.window, x, y), Ok(true));
            println!("RAN: the open font list is what shows at its item, and is the window's own");
        }
    }
    assert!(item.capabilities.select, "{item:?}");
    does(platform, item, ElementAction::Select);
    for pause in [0, 500, 2000] {
        sleep(std::time::Duration::from_millis(pause));
        let root = read(platform, character_map);
        let combo = font(&root);
        let list = font_list(&root);
        let items = list
            .map(|list| list.children.as_slice())
            .unwrap_or_default();
        let chosen = items
            .iter()
            .filter(|item| item.state.selected == Some(true));
        let chosen: Vec<&str> = chosen.map(|item| item.name.as_str()).collect();
        crate::common::probe::step(&format!(
            "after the select of {:?}: the combo box is expanded {:?} and holds {:?}; its list \
             is in the tree: {}, with {} items, {} of that name, selected {chosen:?}",
            item.name,
            combo.state.expanded,
            combo.value,
            list.is_some(),
            items.len(),
            items.iter().filter(|now| now.name == item.name).count(),
        ));
    }
    let the_item = |root: &RawElement| {
        let items = font_list(root).map(|list| list.children.iter());
        items?.find(|now| now.name == item.name).cloned()
    };
    let root = becomes(platform, &the_item, |item| item.state.selected, true);

    does(platform, &font(&root), ElementAction::Collapse);
    let root = becomes(platform, &|root| Some(font(root)), expanded, false);

    // Last: it adds controls to the window, and takes them away again.
    let check_box = advanced(&root);
    assert!(check_box.capabilities.toggle, "{check_box:?}");
    assert_eq!(check_box.state.checked, Some(false));
    does(platform, &check_box, ElementAction::Toggle);
    let root = becomes(platform, &|root| Some(advanced(root)), checked, true);
    does(platform, &advanced(&root), ElementAction::Toggle);
    becomes(platform, &|root| Some(advanced(root)), checked, false);
}

#[test]
#[ignore = "starts two Character Maps on the real desktop"]
fn toggles_expands_selects_and_collapses_in_front_and_behind() {
    let step = crate::common::probe::step;
    let front_now = crate::common::probe::front;
    step(&format!("start; in front: {}", front_now()));
    let (_alone, mut platform) = desktop();
    // At most one of the two is in front, so one or both are acted on behind.
    let character_maps = [start(&mut platform), start(&mut platform)];
    step(&format!("two Character Maps; in front: {}", front_now()));
    // Whichever of the two is going to come to the front is there by now.
    sleep(4 * SETTLE);
    let listed = platform.windows().map(|all| {
        let said = |w: offhand_core::platform::Window| (w.app, w.title, w.bounds, w.focused);
        all.into_iter().map(said).collect::<Vec<_>>()
    });
    let displays = platform.displays();
    step(&format!(
        "in front: {}; the windows are {listed:?}; the displays {displays:?}",
        front_now()
    ));
    let [first, second] = &character_maps;
    println!(
        "Character Maps: {:#x} and {:#x}",
        first.window.0, second.window.0
    );
    for (number, character_map) in character_maps.iter().enumerate() {
        let before = front(&mut platform);
        let place = if before == Some(character_map.window) {
            "in front"
        } else if before.is_some_and(|front| character_maps.iter().any(|c| c.window == front)) {
            "behind the other Character Map"
        } else {
            "behind a window that is not ours"
        };
        println!(
            "RAN: Character Map {number} ({:#x}) is {place} ({:#x})",
            character_map.window.0,
            foreground()
        );
        changes_state(&mut platform, character_map);
        step(&format!(
            "Character Map {number} done; in front: {}",
            front_now()
        ));
    }
}
