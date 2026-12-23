//! How a window is read in parts, while UI Automation cannot read it whole
//! for an open list of version 5 of the controls (`tree::open_list`), and
//! whom an open list holds up. The stand-ins are those of `own_lists`, on a
//! desktop of offhand's own, so nothing comes to the person's desktop.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_open_lists -- --ignored
//! --test-threads=1 --nocapture`: Windows refuses to start UI Automation on
//! two threads of a process at the same moment.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::{BETWEEN_COLUMNS, Role};
use offhand_core::platform::{Platform, RawElement};
use own_desk::{all, find, wait_for};
use own_forms::{Form, WAIT, listed, options, show};

/// The numbers of the elements of `root`, in order. No two have one.
fn handles(root: &RawElement) -> Vec<u64> {
    let mut handles: Vec<_> = all(root).iter().map(|e| e.handle.0).collect();
    handles.sort_unstable();
    let count = handles.len();
    handles.dedup();
    assert_eq!(handles.len(), count, "each number once");
    handles
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn no_number_of_an_element_is_given_out_again_after_a_read_in_parts() {
    let mut form = Form::start(false, "lists");
    form.press_button_of("Fruit");
    let mut last = 0;
    for _ in 0..3 {
        let root = form.read();
        assert_eq!(options(&root).len(), 3, "its list is open");
        let numbers = handles(&root);
        assert!(numbers[0] > last, "{} after {last}", numbers[0]);
        last = numbers[numbers.len() - 1];
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn an_open_list_in_a_password_field_is_as_secret_as_the_field() {
    let mut form = Form::start(false, "aside");
    form.press_button_of("Within");
    let secret = find(&form.read(), Role::TextField, "Secret");
    assert_eq!(options(&secret), ["Apples", "Pears", "Plums"]);
    for part in all(&secret) {
        assert!(part.state.password, "{part:?}");
        assert_eq!(part.value, None, "{part:?}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_window_of_its_own_handle_is_left_out_of_a_read_in_parts() {
    let mut form = Form::start(false, "aside");
    let root = form.read();
    let titled = |root: &RawElement| all(root).iter().any(|e| e.name == "aside");
    assert!(titled(&root), "UI Automation has it in its owner's window");
    form.press_button_of("Fruit");
    assert!(titled(&form.read()));
    // From here on it is read by its own handle.
    let owned = form.platform.owned(form.window);
    assert_eq!(owned.expect("the window answers").len(), 1);
    let open = form.read();
    assert_eq!(options(&open).len(), 3, "the list is still open");
    assert!(!titled(&open));
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn the_columns_of_a_list_read_the_same_while_another_list_is_open() {
    let mut form = Form::start(false, "rows");
    let rows = |root: &RawElement| {
        let rows = all(root).into_iter();
        let rows = rows.filter(|e| e.role == Role::ListItem && e.name.starts_with("Order "));
        rows.map(|e| (e.name.clone(), e.value.clone()))
            .collect::<Vec<_>>()
    };
    let expected: Vec<_> = (1..=40)
        .map(|n| {
            let columns = [format!("City {n}"), format!("{n}.50")].join(BETWEEN_COLUMNS);
            (format!("Order {n}"), Some(columns))
        })
        .collect();
    assert_eq!(rows(&form.read()), expected, "those off screen too");
    form.press_button_of("Fruit");
    let open = form.read();
    assert_eq!(options(&find(&open, Role::ComboBox, "Fruit")).len(), 3);
    assert_eq!(form.platform.moved(form.window), Ok(None), "read in parts");
    assert_eq!(rows(&open), expected);
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn nothing_is_said_of_a_window_that_only_a_read_in_parts_shows() {
    let mut form = Form::start(false, "lists");
    form.read();
    assert_eq!(form.platform.moved(form.window), Ok(Some(false)));
    form.press_button_of("Fruit");
    // The window was read last while its list was closed. A look fails that
    // the list opens under, as it can a moment after the press.
    let said = wait_for(|| form.platform.moved(form.window).ok());
    assert_eq!(said, Some(None));
    form.press_button_of("Fruit");
    // The press can be done a moment before the list is off the screen, and
    // a read made then is one in parts still.
    let said = wait_for(|| {
        form.read();
        form.platform.moved(form.window).transpose()
    });
    assert_eq!(said, Some(Ok(false)));
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn an_app_that_hangs_with_its_list_open_is_not_waited_for() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "busy");
        let desktop = form.platform.own_desktop().expect("it has one").to_owned();
        show(&form.job, &desktop, styles, "lists", "another");
        let another = listed(&mut form.platform, "another");
        form.platform.snapshot(another).expect("it is read");
        // The app hangs for 14 s, from 1.5 s after its list opened.
        form.press_button_of("Mid");
        sleep(Duration::from_secs(2));

        // An app beside it has nothing to wait for.
        let began = Instant::now();
        form.platform.snapshot(another).expect("it is read");
        let took = began.elapsed();
        assert!(took < WAIT, "{took:?}, styles {styles}");
        // The app itself is waited for once.
        let began = Instant::now();
        let read = form.platform.snapshot(form.window);
        let took = began.elapsed();
        assert!(took < WAIT * 2, "{took:?}, styles {styles}");
        let failed = read.expect_err("it hangs").message;
        assert!(failed.contains("did not answer"), "{failed}");
    }
}
