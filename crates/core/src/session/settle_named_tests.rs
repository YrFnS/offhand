//! A line that calls its element by name ends as one that gives a number
//! does: where nothing changed, one look says that the snapshot holds.

use super::Screen;
use super::fixtures::{batch, node, show, tree, tree_with};
use super::settle_long_tests::observed;
use crate::perception::Role;
use crate::platform::RawElement;

const UNCHANGED: Screen = Screen::Unchanged { looks: 3 };
const SAVE: &str = r#"click "Save draft""#;

/// `tree()` with two buttons "Row" at its end, #9 and #10, which the OS
/// tells apart by `told`, if by anything.
fn rows(told: Option<[u64; 2]>) -> RawElement {
    let mut root = tree();
    for at in 0..2 {
        let mut row = node(9 + at, Role::Button, "Row", Some((100, 300, 80, 20)));
        row.capabilities.press = true;
        row.identity = told.map(|told| told[usize::from(at == 1)]);
        root.children.push(row);
    }
    root
}

#[test]
fn after_a_line_by_name_that_changed_nothing_one_look_says_that_the_snapshot_holds() {
    let (mut quick, mut session) = observed(5);
    let result = session.run(&mut quick, 1, &batch(SAVE)).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(result.screen, UNCHANGED);
    let settled = session.settle_on_screen(&mut quick).unwrap();
    // As after `click #2`: the snapshot's number, of what is on screen.
    let said = (settled.same, settled.on_screen_only, settled.number);
    assert_eq!(said, (true, true, 1));
    // A look for the name, three after the line, and one for the answer.
    assert_eq!((quick.reads, quick.looks), (0, 1 + 3 + 1));
}

#[test]
fn a_number_is_good_after_a_line_by_name_that_read_the_window_and_ended_with_one_look() {
    // The second name is read for, since a line acted before it.
    numbers_are_good_after(&format!("{SAVE}\n{SAVE}"));
}

#[test]
fn a_wait_for_a_text_before_a_line_by_number_ends_as_a_line_by_name_does() {
    const WAITED: &str = "wait \"Row\"\nclick #2";
    // The wait read the window too: the numbers are good in the next call.
    numbers_are_good_after(WAITED);
    // And where two alike changed places since the snapshot, #9 is the
    // other row now, so the window is read for the answer.
    let (mut quick, mut session) = observed(5);
    show(&mut quick.fake, rows(Some([1, 2])));
    let (number, _) = session.observe(&mut quick).unwrap();
    show(&mut quick.fake, rows(Some([2, 1])));
    let result = session.run(&mut quick, number, &batch(WAITED)).unwrap();
    assert_eq!(result.screen, UNCHANGED);
    let settled = session.settle_on_screen(&mut quick).unwrap();
    let said = (settled.same, settled.on_screen_only, settled.number);
    assert_eq!(said, (false, false, number + 1));
}

/// `lines` read the window once and change nothing: one look ends them,
/// and a number of the snapshot is good in the next batch.
fn numbers_are_good_after(lines: &str) {
    let (mut quick, mut session) = observed(5);
    // Nothing tells the two rows apart, so the number of one is good in
    // the reading it is of, and in no other.
    show(&mut quick.fake, rows(None));
    let (number, _) = session.observe(&mut quick).unwrap();
    quick.reads = 0;
    let result = session.run(&mut quick, number, &batch(lines)).unwrap();
    assert_eq!((&result.screen, quick.reads), (&UNCHANGED, 1), "{lines}");
    let settled = session.settle_on_screen(&mut quick).unwrap();
    let said = (settled.on_screen_only, settled.number);
    assert_eq!(said, (true, number), "{lines}");
    let result = session.run(&mut quick, number, &batch("click #9"));
    let result = result.unwrap();
    assert_eq!((result.done, result.stopped), (1, None), "{lines}");
}

#[test]
fn a_line_by_name_whose_element_no_look_sees_has_the_window_read() {
    // The list is not one of the five that are printed, and the second
    // batch stops at a name that is nobody's.
    let unseen = [
        r#"scroll "Inbox" down 1"#,
        "click \"Save draft\"\nclick \"Nowhere\"",
    ];
    for lines in unseen {
        let (mut quick, mut session) = observed(5);
        let result = session.run(&mut quick, 1, &batch(lines)).unwrap();
        assert_eq!((result.done, &result.screen), (1, &UNCHANGED), "{lines}");
        let settled = session.settle_on_screen(&mut quick).unwrap();
        let said = (settled.same, settled.on_screen_only, settled.number);
        assert_eq!(said, (true, false, 1), "{lines}");
    }
}

#[test]
fn a_window_that_reads_otherwise_at_a_line_by_name_is_read_for_the_answer() {
    let (mut quick, mut session) = observed(5);
    let to = |to: &mut RawElement| to.value = Some("ana".to_owned());
    show(&mut quick.fake, tree_with("To", to));
    let result = session.run(&mut quick, 1, &batch(SAVE)).unwrap();
    assert_eq!(result.screen, Screen::Changed { looks: 1 });
    let settled = session.settle_on_screen(&mut quick).unwrap();
    let said = (settled.same, settled.on_screen_only, settled.number);
    assert_eq!(said, (false, false, 2));
}

#[test]
fn two_alike_that_changed_places_before_a_line_by_name_have_the_window_read() {
    let (mut quick, mut session) = observed(5);
    show(&mut quick.fake, rows(Some([1, 2])));
    let (number, _) = session.observe(&mut quick).unwrap();
    // They list the same, and #9 is the other row now.
    show(&mut quick.fake, rows(Some([2, 1])));
    let result = session.run(&mut quick, number, &batch(SAVE)).unwrap();
    assert_eq!(result.screen, UNCHANGED);
    let settled = session.settle_on_screen(&mut quick).unwrap();
    let said = (settled.same, settled.on_screen_only, settled.number);
    assert_eq!(said, (false, false, number + 1));
}
