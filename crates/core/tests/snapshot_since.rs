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
    let told = shown(&now, Some(&page(&["one"])), chars);
    assert_eq!(told, format!("since snapshot 7: new #3\n{whole}"));
    assert_eq!(shown(&now, Some(&page(&["one", "two"])), chars), whole);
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
        350,
    );
    assert!(
        text.starts_with(
            "since snapshot 7: 3 new, 0 changed, 3 gone; the other 17 read as before, with the \
             same numbers but #5-#20 now #2-#17\n"
        ),
        "{text}"
    );
    assert!(
        text.ends_with(
            "\nnew #20 text \"row 21\"\n\
             gone #2 text \"row 0\", #3 text \"row 1\", #4 text \"row 2\"\n\
             cut after #20: 20 of 38 elements\n"
        ),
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
        text.ends_with(
            ", with the same numbers\nnew #40 text \"changed\"\ngone #40 text \"row 38\"\n"
        ),
        "{text}"
    );
    // One row more at the top moves the number of each below it.
    rows.insert(0, "first");
    let text = shown(&page(&rows), Some(&before), 400);
    assert!(text.starts_with("since snapshot 7: 2 new, 0 changed, 1 gone; the other 40 "));
    let numbers = ", with the same numbers but #2-#41 now #3-#42\n";
    assert!(text.contains(numbers), "{text}");
    assert!(
        text.contains("\nnew #2 text \"first\"\nnew #41 text \"changed\"\n"),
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
    assert!(
        text.starts_with("since snapshot 7: 0 new, 1 changed, 0 gone; the other 41 "),
        "{text}"
    );
    let same = shown(&was, Some(&was), 1000);
    assert!(same.starts_with("since snapshot 7: 0 new, 0 changed, 0 gone; the other 41 "));
}

#[test]
fn a_line_that_reads_as_another_is_new_once_there_are_more_of_them() {
    let row = vec!["same"; 40];
    let more = vec!["same"; 41];
    let text = shown(&page(&more), Some(&page(&row)), 400);
    assert!(
        text.starts_with("since snapshot 7: 1 new, 0 changed, 0 gone"),
        "{text}"
    );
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
    let dialog = ", with the same numbers but #1-#41 now #3-#43\n\
                  dialog in front of the window:\n\
                  new #1 window \"Sure?\"\nnew #2 text \"Yes\"\n";
    assert!(text.ends_with(dialog), "{text}");
}

#[test]
fn another_page_is_shown_whole_however_long_and_so_is_the_first() {
    let long: Vec<String> = (0..40).map(|row| format!("row {row}")).collect();
    let rows: Vec<&str> = long.iter().map(String::as_str).collect();
    let now = page(&rows);
    let whole = shown(&now, None, usize::MAX);
    assert_eq!(shown(&now, None, 400), whole);
    let told = shown(&now, Some(&page(&["another"])), 400);
    let line = "since snapshot 7: new #2-#41; gone #2 text \"another\"\n";
    assert_eq!(told, format!("{line}{whole}"));
}

/// A window of forty rows and what `shape` makes of the first ones, each with
/// what the system tells it by.
fn known(shape: Vec<RawElement>) -> Snapshot {
    let mut all = shape;
    all.extend(texts(&["padding"; 40]));
    Snapshot::from_tree(node(Role::Window, "w", all))
}

fn told_apart(role: Role, name: &str, identity: u64) -> RawElement {
    let mut one = node(role, name, Vec::new());
    one.identity = Some(identity);
    one
}

#[test]
fn a_changed_element_is_named_with_what_it_was() {
    let shape = |name: &str, value: &str, checked| {
        let mut field = told_apart(Role::TextField, "User", 1);
        field.value = Some(value.to_owned());
        field.capabilities.set_value = true;
        let mut check = told_apart(Role::CheckBox, "Remember me", 2);
        check.state.checked = Some(checked);
        vec![told_apart(Role::Button, name, 3), field, check]
    };
    let was = known(shape("Show", "", false));
    let mut now = shape("Hide", "sam", true);
    now.insert(0, told_apart(Role::Text, "Saved", 9));
    let text = shown(&known(now), Some(&was), 500);
    assert_eq!(
        text,
        "since snapshot 7: 1 new, 3 changed, 0 gone; the other 41 read as before, with the same \
         numbers but #2-#44 now #3-#45\n\
         new #2 text \"Saved\"\n\
         changed #3 button \"Hide\", was #2 \"Show\"\n\
         changed #4 field \"User\"=\"sam\" set, was #3 =\"\"\n\
         changed #5 checkbox \"Remember me\" checked, was #4 unchecked\n"
    );
}

#[test]
fn of_elements_that_read_alike_it_is_the_one_that_went_that_is_gone() {
    let all = |ids: &[u64]| {
        let one = |id: &u64| told_apart(Role::Button, "Delete", *id);
        known(ids.iter().map(one).collect())
    };
    let text = shown(&all(&[2, 3]), Some(&all(&[1, 2, 3])), 400);
    assert!(text.ends_with("\ngone #2 button \"Delete\"\n"), "{text}");
    assert!(text.contains(", with the same numbers but #3-#44 now #2-#43\n"));
    // An app that numbers its rows by their places moved none of them.
    let rows = |first: u64| {
        let row = |at: u64| told_apart(Role::ListItem, &format!("row {}", first + at), at);
        known((0..10).map(row).collect())
    };
    let text = shown(&rows(1), Some(&rows(0)), 400);
    assert!(text.contains(": 1 new, 0 changed, 1 gone;"), "{text}");
}
