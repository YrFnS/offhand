//! The real desktop. Ignored by default; run it by hand with
//! `cargo test -p offhand-windows -- --ignored --nocapture`.
//!
//! It starts Character Map, reads that one window and stops the process it
//! started. It reads no other window and sends nothing to any.

#![cfg(windows)]

use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{
    ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};
use offhand_windows::WindowsPlatform;

const PATIENCE: Duration = Duration::from_secs(10);

/// Character Map, stopped when the test ends, however it ends.
struct CharacterMap(Child);

impl Drop for CharacterMap {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// Asks again until `ask` answers or patience runs out.
fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

fn flatten<'a>(element: &'a RawElement, found: &mut Vec<&'a RawElement>) {
    found.push(element);
    for child in &element.children {
        flatten(child, found);
    }
}

fn handles(root: &RawElement) -> Vec<ElementHandle> {
    let mut elements = Vec::new();
    flatten(root, &mut elements);
    elements.iter().map(|element| element.handle).collect()
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn reads_the_window_of_character_map() {
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    let before: Vec<WindowHandle> = platform
        .windows()
        .unwrap()
        .iter()
        .map(|window| window.handle)
        .collect();

    let mut character_map = CharacterMap(Command::new("charmap.exe").spawn().unwrap());
    let is_new = |window: &Window| {
        window.app.eq_ignore_ascii_case("charmap") && !before.contains(&window.handle)
    };
    let window = wait_for(|| platform.windows().unwrap().into_iter().find(is_new))
        .expect("Character Map opens a window");
    assert!(
        character_map.0.try_wait().unwrap().is_none(),
        "the window belongs to the process this test started"
    );
    assert!(!window.title.is_empty());
    assert!(window.bounds.width > 0 && window.bounds.height > 0);

    let started = Instant::now();
    let root = platform.snapshot(window.handle).unwrap();
    let elapsed = started.elapsed();
    let mut elements = Vec::new();
    flatten(&root, &mut elements);
    println!(
        "Character Map: {} elements in {} ms",
        elements.len(),
        elapsed.as_millis()
    );

    assert_eq!(root.role, Role::Window);
    assert_eq!(root.name, window.title);
    assert!(root.bounds.is_some());
    let named_button = |element: &&RawElement| {
        element.role == Role::Button && !element.name.is_empty() && element.capabilities.press
    };
    assert!(elements.iter().any(named_button));
    let inside = &elements[1..];
    assert!(inside.iter().any(|element| element.bounds.is_some()));
    assert!(inside.iter().any(|element| element.value.is_some()));
    assert!(elements.iter().all(|element| !element.state.password));

    // No two elements share a handle, in one snapshot or across two.
    let mut seen = handles(&root);
    seen.extend(handles(&platform.snapshot(window.handle).unwrap()));
    let total = seen.len();
    seen.sort_by_key(|handle| handle.0);
    seen.dedup();
    assert_eq!(seen.len(), total);

    let press = platform.act(root.handle, &ElementAction::Press);
    assert_eq!(press.unwrap_err().code, ErrorCode::Unsupported);
    let typed = platform.input(&InputEvent::Text("x".to_owned()));
    assert_eq!(typed.unwrap_err().code, ErrorCode::Unsupported);

    drop(character_map);
    let gone = wait_for(|| platform.snapshot(window.handle).err())
        .expect("a closed window cannot be read");
    assert_eq!(gone.code, ErrorCode::StaleRef);
}
