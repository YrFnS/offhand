//! What a caller is shown of a window after its lines: all of it, or what
//! it was not shown before.

use offhand_core::config::Limits;
use offhand_core::perception::{Filter, Role, Snapshot, after};
use offhand_core::platform::{ElementHandle, RawElement, WindowHandle};

fn node(role: Role, name: &str, children: Vec<RawElement>) -> RawElement {
    let mut node = RawElement::new(ElementHandle(0), role, name);
    node.children = children;
    node
}

fn texts(names: &[&str]) -> Vec<RawElement> {
    (names.iter())
        .map(|name| node(Role::Text, name, Vec::new()))
        .collect()
}

fn page(names: &[&str]) -> Snapshot {
    Snapshot::from_tree(node(Role::Window, "w", texts(names)))
}

/// What is shown of `now` after `before`, which was snapshot 7.
fn shown(now: &Snapshot, before: Option<&Snapshot>, chars: usize) -> String {
    let (all, limits) = (Filter::default(), Limits::default());
    let view = |of: &'_ Snapshot| of.view(&all, &limits).map(|view| view.to_text());
    assert!(view(now).is_ok());
    let before = before.map(|before| before.view(&all, &limits).expect("a view"));
    let before = before.as_ref().map(|before| (7, before));
    after(&now.view(&all, &limits).expect("a view"), before, chars)
}

#[test]
fn a_window_that_fits_is_shown_whole() {
    let now = page(&["one", "two"]);
    let whole = "#1 window \"w\"\n #2 text \"one\"\n #3 text \"two\"\n";
    let chars = whole.chars().count();
    assert_eq!(shown(&now, Some(&page(&["one"])), chars), whole);
    assert_eq!(shown(&now, None, chars), whole);
}

#[test]
fn what_a_list_no_longer_holds_is_counted_and_what_the_cap_left_out_is_said() {
    let long: Vec<String> = (0..40).map(|row| format!("row {row}")).collect();
    let rows: Vec<&str> = long.iter().map(String::as_str).collect();
    // A list that was scrolled by three rows, of which 20 elements print.
    let limits = Limits {
        snapshot_elements: 20,
        ..Limits::default()
    };
    let (was, now) = (page(&rows), page(&rows[3..]));
    let view = |of: &Snapshot| {
        of.view(&Filter::default(), &limits)
            .expect("a view")
            .to_text()
    };
    assert!(view(&now).ends_with("cut after #20: 20 of 38 elements\n"));
    let all = Filter::default();
    let before = was.view(&all, &limits).expect("a view");
    let text = after(
        &now.view(&all, &limits).expect("a view"),
        Some((7, &before)),
        300,
    );
    assert!(
        text.starts_with(
            "3 of 20 elements are new or read otherwise than in snapshot 7, and 3 of that one \
             are no longer listed; "
        ),
        "{text}"
    );
    assert!(
        text.ends_with("\n#20 text \"row 21\"\ncut after #20: 20 of 38 elements\n"),
        "{text}"
    );
}

#[test]
fn of_a_longer_one_only_what_is_new_is_shown() {
    let long: Vec<String> = (0..40).map(|row| format!("row {row}")).collect();
    let mut rows: Vec<&str> = long.iter().map(String::as_str).collect();
    let before = page(&rows);
    rows[38] = "changed";
    let text = shown(&page(&rows), Some(&before), 400);
    assert!(
        text.ends_with(", under the same numbers\n#40 text \"changed\"\n"),
        "{text}"
    );
    // One row more at the top moves the number of each below it.
    rows.insert(0, "first");
    let text = shown(&page(&rows), Some(&before), 400);
    assert!(text.starts_with("2 of 42 elements are new"), "{text}");
    assert!(text.contains(", under new numbers: observe with"), "{text}");
    assert!(
        text.ends_with("\n#2 text \"first\"\n#41 text \"changed\"\n"),
        "{text}"
    );
}

#[test]
fn a_change_in_what_the_snapshot_cuts_is_new_too() {
    let row = |end: &str| {
        let mut row = node(Role::ListItem, "Spooler", Vec::new());
        row.value = Some(format!("{} | {end}", "a".repeat(1000)));
        row
    };
    let list = |rows| Snapshot::from_tree(node(Role::Window, "w", rows));
    let before = || (0..40).map(|_| row("one"));
    let was = list(before().collect());
    // Cut to what a row may take, the last rows of the two read the same.
    let now = list(before().chain([row(&"b".repeat(999))]).collect());
    let then = list(before().chain([row(&"b".repeat(998))]).collect());
    let text = shown(&now, Some(&then), 1000);
    assert!(text.starts_with("1 of 42 elements are new"), "{text}");
    assert!(shown(&was, Some(&was), 1000).starts_with("0 of 41 elements"));
}

#[test]
fn a_line_that_reads_as_another_is_new_once_there_are_more_of_them() {
    let row = vec!["same"; 40];
    let more = vec!["same"; 41];
    let text = shown(&page(&more), Some(&page(&row)), 400);
    assert!(text.starts_with("1 of 42 elements are new"), "{text}");
    assert!(text.contains(" and 0 of that one are no longer"), "{text}");
}

#[test]
fn a_dialog_that_opened_is_named_as_one() {
    let long: Vec<String> = (0..40).map(|row| format!("row {row}")).collect();
    let rows: Vec<&str> = long.iter().map(String::as_str).collect();
    let window = || node(Role::Window, "w", texts(&rows));
    let dialog = node(Role::Window, "Sure?", texts(&["Yes"]));
    let owned = vec![(WindowHandle(2), dialog)];
    let now = Snapshot::with_owned(WindowHandle(1), owned, window());
    let text = shown(&now, Some(&Snapshot::from_tree(window())), 400);
    let dialog = "\ndialog in front of the window:\n#1 window \"Sure?\"\n#2 text \"Yes\"\n";
    assert!(text.ends_with(dialog), "{text}");
}

#[test]
fn another_page_is_shown_whole_however_long_and_so_is_the_first() {
    let long: Vec<String> = (0..40).map(|row| format!("row {row}")).collect();
    let rows: Vec<&str> = long.iter().map(String::as_str).collect();
    let now = page(&rows);
    let whole = shown(&now, None, usize::MAX);
    assert_eq!(shown(&now, None, 400), whole);
    assert_eq!(shown(&now, Some(&page(&["another"])), 400), whole);
}
