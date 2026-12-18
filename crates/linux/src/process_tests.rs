use crate::process::{file_name, read, start_field};

/// A line of `/proc/<pid>/stat` for a process named `name`, started at
/// tick 8675309.
fn stat(name: &str) -> String {
    format!(
        "4242 ({name}) S 1 4242 4242 0 -1 4194560 1554 0 0 0 12 5 0 0 20 0 3 0 8675309 \
         233996288 6104 18446744073709551615 1 1 0 0 0 0 0 4096 65536 0 0 0 17 3 0 0 0 0 0"
    )
}

#[test]
fn the_start_is_field_22() {
    assert_eq!(start_field(&stat("gtk3-demo")), Some(8_675_309));
}

#[test]
fn a_name_with_spaces_and_brackets_does_not_move_the_fields() {
    assert_eq!(start_field(&stat("Web Content")), Some(8_675_309));
    assert_eq!(start_field(&stat("a) S 1 (b")), Some(8_675_309));
}

#[test]
fn text_that_is_no_stat_line_has_no_start() {
    assert_eq!(start_field(""), None);
    assert_eq!(start_field("4242 (cut) S 1 4242"), None);
    assert_eq!(start_field("no bracket at all"), None);
}

#[test]
fn a_replaced_program_keeps_its_name() {
    assert_eq!(file_name("firefox (deleted)"), "firefox");
    assert_eq!(file_name("firefox"), "firefox");
}

#[test]
fn this_process_is_read_and_a_process_that_is_not_there_is_not() {
    let (started, name) = read(std::process::id());
    assert!(started.is_some());
    assert!(!name.is_empty());
    // Linux gives out no process id this high.
    assert_eq!(read(u32::MAX), (None, String::new()));
}
