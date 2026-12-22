//! What a view keeps when the filter keeps more than the cap.

use super::*;
use crate::config::Limits;
use crate::perception::State;
use crate::platform::{ElementHandle, RawElement, WindowHandle};

type Rect = Option<(i32, i32, u32, u32)>;

const ON: Rect = Some((10, 10, 100, 20));
const BELOW: Rect = Some((10, 900, 100, 20));

fn node(role: Role, name: &str, rect: Rect) -> RawElement {
    let mut node = RawElement::new(ElementHandle(0), role, name);
    node.bounds = rect.map(|(x, y, width, height)| Bounds {
        x,
        y,
        width,
        height,
    });
    node
}

/// A window at `rect` over one text per entry of `rows`: #2 on.
fn window(rect: Rect, rows: &[Rect]) -> RawElement {
    let mut window = node(Role::Window, "w", rect);
    window.children = rows.iter().map(|at| node(Role::Text, "row", *at)).collect();
    window
}

fn page(rows: &[Rect]) -> Snapshot {
    Snapshot::from_tree(window(Some((0, 0, 800, 600)), rows))
}

fn view<'a>(snapshot: &'a Snapshot, filter: &Filter, cap: usize) -> View<'a> {
    let limits = Limits {
        snapshot_elements: cap,
        ..Limits::default()
    };
    snapshot.view(filter, &limits).expect("no unknown subtree")
}

fn ids(view: &View<'_>) -> Vec<u32> {
    view.elements().iter().map(|element| element.id).collect()
}

fn last_line(view: &View<'_>) -> String {
    view.to_text().lines().last().unwrap_or_default().to_owned()
}

fn rows_only() -> Filter {
    Filter {
        role: Some(Role::Text),
        ..Filter::default()
    }
}

#[test]
fn under_the_cap_the_off_screen_elements_are_printed_too() {
    let snapshot = page(&[BELOW, ON]);
    let view = view(&snapshot, &Filter::default(), 3);
    assert_eq!(ids(&view), [1, 2, 3]);
    assert_eq!(view.cut_after(), None);
    assert!(view.to_json().get("outside_view").is_none());
    assert_eq!(view.to_text().lines().count(), 3);
}

#[test]
fn over_the_cap_only_what_is_on_screen_is_kept() {
    let snapshot = page(&[BELOW, ON, BELOW, ON, BELOW]);
    let view = view(&snapshot, &Filter::default(), 5);
    assert_eq!(ids(&view), [1, 3, 5]);
    assert_eq!(view.total(), 6);
    assert_eq!(view.cut_after(), Some(5));
    assert_eq!(view.to_json()["outside_view"], 3);
    assert_eq!(
        last_line(&view),
        "3 of 6 elements shown, the rest are outside the visible part: \
         scroll, or ask by text, role or within"
    );
}

#[test]
fn more_on_screen_than_the_cap_is_said() {
    let snapshot = page(&[BELOW, ON, ON, ON]);
    let view = view(&snapshot, &Filter::default(), 3);
    assert_eq!(ids(&view), [1, 3, 4]);
    assert_eq!(view.to_json()["outside_view"], 1);
    assert_eq!(
        last_line(&view),
        "cut after #4: 3 of 5 elements, the visible part holds more: \
         ask by text, role or within"
    );
}

#[test]
fn with_nothing_on_screen_the_first_are_kept_as_before() {
    for snapshot in [
        page(&[BELOW, BELOW, BELOW]),
        page(&[None, None, None]),
        // Only the window itself has a place: a minimized one.
        page(&[Some((10, 10, 0, 0)), BELOW, None]),
        Snapshot::from_tree(window(None, &[ON, ON, ON])),
    ] {
        let view = view(&snapshot, &Filter::default(), 2);
        assert_eq!(ids(&view), [1, 2]);
        assert!(view.to_json().get("outside_view").is_none());
        assert_eq!(last_line(&view), "cut after #2: 2 of 4 elements");
    }
}

#[test]
fn an_empty_or_merely_touching_rectangle_is_not_on_screen() {
    let snapshot = page(&[
        Some((10, 10, 0, 20)),
        Some((10, 10, 20, 0)),
        Some((800, 10, 20, 20)),
        Some((10, -20, 20, 20)),
        Some((799, 599, 20, 20)),
    ]);
    assert_eq!(ids(&view(&snapshot, &Filter::default(), 4)), [1, 6]);
}

#[test]
fn an_owned_menu_is_judged_by_its_own_rectangle() {
    let menu = window(
        Some((700, 500, 300, 400)),
        &[Some((900, 800, 80, 20)), Some((10, 10, 80, 20))],
    );
    let root = window(
        Some((0, 0, 800, 600)),
        &[BELOW, ON, Some((900, 800, 80, 20))],
    );
    let snapshot = Snapshot::with_owned(WindowHandle(1), vec![(WindowHandle(2), menu)], root);
    // #2 reaches outside the window and is in the menu; #3 is the reverse.
    assert_eq!(ids(&view(&snapshot, &Filter::default(), 6)), [1, 2, 4, 6]);
}

#[test]
fn a_monitor_left_of_and_above_the_first_counts() {
    let snapshot = Snapshot::from_tree(window(
        Some((-1920, -1080, 1920, 1080)),
        &[Some((10, 10, 100, 20)), Some((-1900, -1000, 100, 20))],
    ));
    assert_eq!(ids(&view(&snapshot, &Filter::default(), 2)), [1, 3]);
}

#[test]
fn a_filtered_view_fills_up_with_off_screen_elements_in_tree_order() {
    let snapshot = page(&[BELOW, BELOW, ON, BELOW, ON]);
    let text = Filter {
        text: Some("row".to_owned()),
        ..Filter::default()
    };
    let subtree = Filter {
        subtree: Some(1),
        ..Filter::default()
    };
    for filter in [rows_only(), text] {
        let view = view(&snapshot, &filter, 3);
        assert_eq!(ids(&view), [2, 4, 6], "{filter:?}");
        assert_eq!(view.total(), 5);
        assert_eq!(view.to_json()["outside_view"], 2);
    }
    assert_eq!(ids(&view(&snapshot, &subtree, 4)), [1, 2, 4, 6]);
    // `interactive` asks for nothing in particular, so it does not fill up.
    let interactive = Filter {
        interactive: true,
        ..Filter::default()
    };
    let mut root = window(Some((0, 0, 800, 600)), &[BELOW, ON, BELOW]);
    for child in &mut root.children {
        child.capabilities.press = true;
    }
    let pressable = Snapshot::from_tree(root);
    assert_eq!(ids(&view(&pressable, &interactive, 2)), [3]);
}

/// A window over a named group, a silent group, and under that two silent
/// elements and a button.
fn nested() -> Snapshot {
    let mut button = node(Role::Button, "Go", ON);
    button.capabilities.press = true;
    let mut off = node(Role::Group, "", ON);
    off.state.enabled = false;
    off.state.selected = Some(false);
    let mut inner = node(Role::Group, "", ON);
    inner.children = vec![off, node(Role::Other, "", ON), button];
    let mut outer = node(Role::Group, "Bar", ON);
    outer.children = vec![inner];
    let mut root = node(Role::Window, "", None);
    root.children = vec![outer];
    Snapshot::from_tree(root)
}

#[test]
fn an_element_that_says_nothing_is_left_out_and_ids_stay() {
    let snapshot = nested();
    let view = view(&snapshot, &Filter::default(), 3);
    // #1 is silent too, but a root.
    assert_eq!(ids(&view), [1, 2, 6]);
    assert_eq!((view.total(), view.cut_after()), (3, None));
    assert_eq!(
        view.to_text(),
        "#1 window\n #2 group \"Bar\"\n  #6 button \"Go\" click\n"
    );
    let json = view.to_json();
    assert_eq!(json["elements"][2]["id"], 6);
    assert_eq!(json["elements"][2]["depth"], 3);
}

#[test]
fn a_silent_element_asked_for_by_role_or_id_is_kept() {
    let snapshot = nested();
    let groups = Filter {
        role: Some(Role::Group),
        ..Filter::default()
    };
    let view_of_groups = view(&snapshot, &groups, 9);
    assert_eq!(ids(&view_of_groups), [2, 3, 4]);
    assert_eq!(
        view_of_groups.to_text(),
        "#2 group \"Bar\"\n #3 group\n  #4 group disabled\n"
    );
    let inner = Filter {
        subtree: Some(3),
        ..Filter::default()
    };
    assert_eq!(ids(&view(&snapshot, &inner, 9)), [3, 6]);
}

#[test]
fn a_state_word_keeps_an_element() {
    let states: [fn(&mut State); 4] = [
        |state| state.focused = true,
        |state| state.checked = Some(false),
        |state| state.expanded = Some(false),
        |state| state.selected = Some(true),
    ];
    let mut root = window(None, &[]);
    for set in states {
        let mut child = node(Role::Group, "", None);
        set(&mut child.state);
        root.children.push(child);
    }
    let snapshot = Snapshot::from_tree(root);
    assert_eq!(
        ids(&view(&snapshot, &Filter::default(), 9)),
        [1, 2, 3, 4, 5]
    );
}

#[test]
fn an_uncle_is_not_taken_for_an_ancestor() {
    let mut aunt = node(Role::Group, "", None);
    aunt.children = vec![node(Role::Text, "b", None)];
    let mut root = node(Role::Window, "w", None);
    root.children = vec![node(Role::Text, "a", None), aunt];
    let snapshot = Snapshot::from_tree(root);
    assert_eq!(
        view(&snapshot, &Filter::default(), 9).to_text(),
        "#1 window \"w\"\n #2 text \"a\"\n #4 text \"b\"\n"
    );
}

#[test]
fn an_owned_part_starts_its_indentation_again() {
    let menu = window(None, &[None]);
    let mut group = node(Role::Group, "g", None);
    group.children = vec![node(Role::Text, "deep", None)];
    let mut root = node(Role::Window, "w", None);
    root.children = vec![group];
    let snapshot = Snapshot::with_owned(WindowHandle(1), vec![(WindowHandle(2), menu)], root);
    // With no root printed, nothing of the menu counts as an ancestor.
    let text = view(&snapshot, &rows_only(), 9).to_text();
    assert!(text.contains("\n#2 text \"row\"\n"), "{text}");
    assert!(text.ends_with("\n#5 text \"deep\"\n"), "{text}");
}
