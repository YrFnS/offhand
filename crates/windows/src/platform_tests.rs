//! The platform on the real desktop, with the one thing only a test inside
//! the crate can do: say that Windows gave a window's handle to another
//! window (`WindowsPlatform::hand_to_another`). Ignored by default; run by
//! hand with `cargo test -p offhand-windows --lib -- --ignored --nocapture`.
//!
//! The test starts Character Map, reads that one window and stops the
//! process it started. Nothing is done to the window: every action here is
//! refused before it reaches it.

use std::ffi::c_void;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementAction, Platform, Window, WindowHandle};
use windows::Win32::Foundation::HWND;

use crate::WindowsPlatform;
use crate::window_list;

/// Character Map, stopped when the test ends, however it ends.
struct CharacterMap(Child);

impl Drop for CharacterMap {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn stale(refused: Result<impl Sized, Error>, call: &str) {
    let Err(error) = refused else {
        panic!("{call} goes through to a window that is not the one listed");
    };
    assert_eq!(error.code, ErrorCode::StaleRef, "{call}");
    let advice = "; list the windows again";
    assert!(error.message.ends_with(advice), "{call}: {}", error.message);
}

#[test]
#[ignore = "starts Character Map on the real desktop"]
fn a_handle_whose_number_went_to_another_window_is_refused() {
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    let before: Vec<Window> = platform.windows().unwrap();
    let character_map = CharacterMap(Command::new("charmap.exe").spawn().unwrap());
    let is_new = |window: &Window| {
        window.app.eq_ignore_ascii_case("charmap")
            && before.iter().all(|old| old.handle != window.handle)
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    let window: WindowHandle = loop {
        if let Some(window) = platform.windows().unwrap().into_iter().find(is_new) {
            break window.handle;
        }
        assert!(Instant::now() < deadline, "Character Map opens a window");
        sleep(Duration::from_millis(100));
    };
    println!(
        "Character Map: window {}, process {}",
        window.0,
        character_map.0.id()
    );

    let root = platform.snapshot(window).expect("the listed window reads");
    let part = root.children.first().expect("the window has parts").handle;
    platform.focused(window).expect("and can be asked about");
    platform.element(part).expect("and so can a part of it");

    let hwnd = HWND(window.0 as usize as *mut c_void);
    let started = Instant::now();
    for _ in 0..1000 {
        window_list::maker(hwnd);
    }
    let micros = started.elapsed().as_secs_f64() * 1000.0;
    println!("asking Windows who made a window: {micros:.1} microseconds a call");

    platform.hand_to_another(window);
    stale(platform.snapshot(window), "snapshot");
    stale(platform.focused(window), "focused");
    stale(platform.element(part), "element");
    stale(platform.act(part, &ElementAction::Focus), "act");
    println!("RAN: snapshot, focused, element and act refused the handle");

    // A new listing is the truth for the handles it holds.
    let listed = platform.windows().unwrap();
    assert!(listed.iter().any(|listed| listed.handle == window));
    platform.snapshot(window).expect("listed anew, it reads");
    println!("RAN: listed anew, the handle names the window listed now");
}
