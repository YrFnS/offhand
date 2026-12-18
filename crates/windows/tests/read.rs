//! Reading one element, and a window that closed, on the real desktop.
//! Ignored by default; run by hand with `cargo test -p offhand-windows -- --ignored --nocapture`.
//!
//! Each test starts its own Character Map and reads that one window (see
//! `common`). A value is set and focus is moved through `act`. Focus moves
//! only in the window in front, and these tests set a value only there
//! too, so each test prints which of its halves ran.

#![cfg(windows)]

mod common;

use std::time::Instant;

use common::{FIELD, act, desktop, find, front, in_front, read, start, wait_for, windows};
use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;

/// Reads, prints how long it took, and fails when the window in front is
/// no longer the same one.
fn timed<T>(
    platform: &mut WindowsPlatform,
    what: &str,
    read: impl FnOnce(&mut WindowsPlatform) -> T,
) -> T {
    let before = front(platform);
    let started = Instant::now();
    let answer = read(platform);
    let millis = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(front(platform), before, "a read leaves the window in front");
    println!("{what}: {millis:.1} ms, window in front stayed: true");
    answer
}

fn set(text: &str) -> ElementAction {
    ElementAction::SetValue(text.to_owned())
}

fn closes(platform: &mut WindowsPlatform, window: WindowHandle) {
    let closed = wait_for(|| {
        windows(platform)
            .iter()
            .all(|w| w.handle != window)
            .then_some(())
    });
    closed.expect("the window closes with its process");
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn reads_one_element_as_it_is_now() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let older = read(&mut platform, &character_map);
    let listed = read(&mut platform, &character_map);
    let field = find(&listed, Role::TextField, FIELD);
    let select = find(&listed, Role::Button, "Select");

    let now = timed(&mut platform, "element, a text field", |p| {
        p.element(field.handle)
    });
    let now = now.expect("the field can be read");
    assert_eq!(
        (now.handle, now.role, now.name.as_str()),
        (field.handle, Role::TextField, FIELD)
    );
    assert_eq!(
        (now.bounds, now.capabilities),
        (field.bounds, field.capabilities)
    );
    assert!(now.children.is_empty() && !now.state.password);
    let now = timed(&mut platform, "element, a button", |p| {
        p.element(select.handle)
    });
    let now = now.expect("the button can be read");
    assert_eq!(
        (now.role, now.name.as_str(), &now.value),
        (Role::Button, "Select", &None)
    );
    // A value that is there whether or not the window is in front.
    let font = find(&listed, Role::ComboBox, "Font :");
    let now = timed(&mut platform, "element, a combo box", |p| {
        p.element(font.handle)
    });
    let value = now.expect("the combo box can be read").value;
    assert!(value.as_ref().is_some_and(|font| !font.is_empty()));
    assert_eq!(value, font.value);

    if in_front(
        &mut platform,
        &character_map,
        "reading a value set through act",
    ) {
        act(&mut platform, field, set("offhand")).unwrap();
        let now = timed(&mut platform, "element, a field just set", |p| {
            p.element(field.handle)
        });
        let value = now.expect("the field can be read").value;
        assert_eq!(value.as_deref().map(str::trim_end), Some("offhand"));
    }

    // From an older snapshot, the one `focused` uses, and never given out.
    let not_kept = [
        find(&older, Role::TextField, FIELD).handle,
        ElementHandle(0),
        ElementHandle(u64::MAX),
    ];
    for handle in not_kept {
        let gone = timed(&mut platform, "element, a handle not kept", |p| {
            p.element(handle)
        });
        assert_eq!(
            gone.expect_err("the handle names nothing").code,
            ErrorCode::StaleRef
        );
    }
    let window = character_map.window;
    drop(character_map);
    closes(&mut platform, window);
    let gone = timed(&mut platform, "element, in a closed window", |p| {
        p.element(field.handle)
    });
    assert_eq!(
        gone.expect_err("the element is gone").code,
        ErrorCode::StaleRef
    );
}

#[test]
#[ignore = "starts two Character Maps on the real desktop"]
fn reads_the_focused_element_of_the_window_in_front() {
    let (_alone, mut platform) = desktop();
    // At most one of the two is in front, so one or both have no focus.
    let [first, second] = [start(&mut platform), start(&mut platform)];
    in_front(&mut platform, &second, "reading the focused element");
    for (number, character_map) in [&first, &second].into_iter().enumerate() {
        let window = character_map.window;
        if front(&mut platform) == Some(window) {
            println!("RAN: Character Map {number} is in front, so its focused element is read");
            let root = read(&mut platform, character_map);
            let field = find(&root, Role::TextField, FIELD);
            act(&mut platform, field, set("offhand")).unwrap();
            act(&mut platform, field, ElementAction::Focus).unwrap();
            let focused = timed(&mut platform, "focused, in the window in front", |p| {
                p.focused(window)
            });
            let focused = focused.unwrap().expect("focus is in the window in front");
            assert_eq!(
                (focused.handle, focused.role),
                (ElementHandle(0), Role::TextField)
            );
            assert_eq!(
                (focused.name.as_str(), focused.bounds),
                (FIELD, field.bounds)
            );
            assert_eq!(focused.value.as_deref().map(str::trim_end), Some("offhand"));
            assert!(focused.state.focused && !focused.state.password);
            assert!(focused.children.is_empty());
        } else {
            println!("RAN: Character Map {number} is not in front, so focus is not in it");
            let focused = timed(&mut platform, "focused, in a window not in front", |p| {
                p.focused(window)
            });
            assert!(focused.unwrap().is_none());
        }
    }
    let window = first.window;
    drop(first);
    closes(&mut platform, window);
    let gone = timed(&mut platform, "focused, in a closed window", |p| {
        p.focused(window)
    });
    assert_eq!(
        gone.expect_err("the window is gone").code,
        ErrorCode::StaleRef
    );
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn the_handle_of_a_closed_window_names_nothing() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let window = character_map.window;
    read(&mut platform, &character_map);
    let asked = platform.focused(window);
    asked.expect("the window that was listed can be asked about");
    println!(
        "RAN: Character Map, window {}, was listed and read",
        window.0
    );

    // Nothing lists the windows between the close and these two calls, so
    // the handle is judged by what the listing above remembered of it.
    drop(character_map);
    let gone = wait_for(|| platform.snapshot(window).err());
    let gone = [
        gone.expect("a closed window cannot be read"),
        platform.focused(window).expect_err("the window is gone"),
    ];
    for error in gone {
        assert_eq!(error.code, ErrorCode::StaleRef);
        let advice = "; list the windows again";
        assert!(error.message.ends_with(advice), "{}", error.message);
    }
    let listed = windows(&mut platform);
    assert!(listed.iter().all(|listed| listed.handle != window));
    // That listing does not hold the handle, so it still names nothing.
    let gone = platform.snapshot(window).expect_err("no listing holds it");
    assert_eq!(gone.code, ErrorCode::StaleRef);
    println!("RAN: once closed, snapshot and focused refused the handle, and no listing held it");
}
