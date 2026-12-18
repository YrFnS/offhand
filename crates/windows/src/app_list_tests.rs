use offhand_core::platform::App;

use crate::app_list::count;
use crate::listed::{Owner, Seen};

fn app(name: &str, pid: u32, windows: usize) -> App {
    App {
        name: name.to_owned(),
        pid,
        windows,
    }
}

/// A window of the app `name` that the process `process` made, which
/// started at `started`.
fn owned(process: u32, started: u64, name: &str) -> (Seen, u32, &str) {
    (Seen::Owned(Owner { process, started }), process, name)
}

/// A window made by the process `process`, which Windows will not open.
fn unopened(process: u32) -> (Seen, u32, &'static str) {
    (Seen::Unopened, process, "")
}

#[test]
fn each_process_is_one_app_with_its_windows_counted() {
    let windows = [
        owned(40, 1, "editor"),
        owned(7, 1, "mail"),
        owned(40, 1, "editor"),
        owned(40, 1, "editor"),
    ];
    assert_eq!(
        count(windows.into_iter()),
        [app("editor", 40, 3), app("mail", 7, 1)]
    );
    assert!(count([].into_iter()).is_empty());
}

#[test]
fn two_windows_of_one_process_are_one_app_with_two_windows() {
    let windows = [owned(40, 1, "editor"), owned(40, 1, "editor")];
    assert_eq!(count(windows.into_iter()), [app("editor", 40, 2)]);
}

#[test]
fn two_processes_of_one_program_are_two_apps() {
    let windows = [owned(40, 1, "editor"), owned(41, 1, "editor")];
    assert_eq!(
        count(windows.into_iter()),
        [app("editor", 40, 1), app("editor", 41, 1)]
    );
}

#[test]
fn a_process_id_given_to_a_later_process_is_two_apps() {
    let windows = [
        owned(40, 1, "editor"),
        owned(40, 2, "mail"),
        owned(40, 1, "editor"),
    ];
    assert_eq!(
        count(windows.into_iter()),
        [app("editor", 40, 2), app("mail", 40, 1)]
    );
}

#[test]
fn a_program_windows_will_not_name_is_listed_with_no_name() {
    assert_eq!(count([owned(9, 1, "")].into_iter()), [app("", 9, 1)]);
}

#[test]
fn a_process_windows_will_not_open_is_one_app_by_its_id() {
    let windows = [unopened(9), unopened(12), unopened(9)];
    assert_eq!(count(windows.into_iter()), [app("", 9, 2), app("", 12, 1)]);
}

#[test]
fn a_process_windows_will_not_open_is_not_one_it_opened() {
    let windows = [owned(9, 1, "editor"), unopened(9)];
    assert_eq!(
        count(windows.into_iter()),
        [app("editor", 9, 1), app("", 9, 1)]
    );
}

#[test]
fn a_window_that_closed_meanwhile_counts_for_nothing() {
    // Whatever id came with it: no window has the handle any more.
    let windows = [
        (Seen::Gone, 0, "editor"),
        owned(40, 1, "editor"),
        (Seen::Gone, 40, "editor"),
    ];
    assert_eq!(count(windows.into_iter()), [app("editor", 40, 1)]);
}
