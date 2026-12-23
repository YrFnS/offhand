//! Tests for `rich_text`. What a window with a long rich text reads as is
//! seen by the ignored test `tests/own_whole_text.rs`.

use std::time::Duration;

use super::TreeReader;
use super::held_tests::one_reader;
use crate::com::ComApartment;

/// The window classes in the table of `reader`, in lower case.
fn classes(reader: &TreeReader) -> Vec<String> {
    // SAFETY: the reader's objects are live, and each number is in the table.
    unsafe {
        let table = reader.automation.ProxyFactoryMapping().expect("a table");
        let entries = 0..table.Count().expect("it says how long it is");
        let class = |at| table.GetEntry(at).and_then(|entry| entry.ClassName());
        let class = |at| String::from_utf16_lossy(&class(at).expect("an entry has a class"));
        entries.map(|at| class(at).to_lowercase()).collect()
    }
}

#[test]
fn a_reader_leaves_rich_text_to_msaa_and_no_other_control_or_reader() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let new = || TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let (reader, other) = (new(), new());
    let all = classes(&other);
    reader
        .read_rich_text_through_msaa()
        .expect("the table can be changed");
    let is_rich = |class: &String| class.contains("richedit");
    assert!(all.iter().any(is_rich), "{all:?}");
    let others: Vec<_> = all.iter().filter(|c| !is_rich(c)).cloned().collect();
    assert_eq!(classes(&reader), others);
    assert_eq!(classes(&other), all);
}
