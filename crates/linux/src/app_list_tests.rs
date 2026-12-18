use offhand_core::platform::App;

use crate::app_list::count;

fn app(name: &str, pid: u32, windows: usize) -> App {
    App {
        name: name.to_owned(),
        pid,
        windows,
    }
}

#[test]
fn windows_of_one_process_are_one_app_in_listing_order() {
    let windows = [
        (Some(7), Some(100), "editor"),
        (Some(9), Some(200), "terminal"),
        (Some(7), Some(100), "editor"),
    ];
    assert_eq!(
        count(windows.into_iter()),
        [app("editor", 7, 2), app("terminal", 9, 1)]
    );
}

#[test]
fn two_processes_of_one_program_are_two_apps() {
    let windows = [
        (Some(7), Some(100), "editor"),
        (Some(8), Some(100), "editor"),
    ];
    assert_eq!(
        count(windows.into_iter()),
        [app("editor", 7, 1), app("editor", 8, 1)]
    );
}

#[test]
fn a_later_process_with_the_same_id_is_another_app() {
    let windows = [
        (Some(7), Some(100), "editor"),
        (Some(7), Some(101), "clock"),
    ];
    assert_eq!(
        count(windows.into_iter()),
        [app("editor", 7, 1), app("clock", 7, 1)]
    );
}

#[test]
fn a_window_that_names_a_process_that_is_not_there_counts_for_no_app() {
    // A window may carry any number: the id of a process that ended, or of
    // one on another computer.
    let windows = [
        (Some(7), None, ""),
        (Some(7), Some(100), "editor"),
        (Some(7), None, ""),
        (Some(9), None, ""),
    ];
    assert_eq!(count(windows.into_iter()), [app("editor", 7, 1)]);
    assert_eq!(count([(Some(9), None, "")].into_iter()), []);
}

#[test]
fn a_window_that_carries_no_process_id_counts_for_no_app() {
    let windows = [(None, None, ""), (Some(7), Some(100), "editor")];
    assert_eq!(count(windows.into_iter()), [app("editor", 7, 1)]);
    assert_eq!(count([(None, None, "")].into_iter()), []);
}
