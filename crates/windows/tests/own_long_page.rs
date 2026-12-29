//! What is on screen of a long web page, looked at without a whole read.
//! Ignored by default. Run the canary first (see `foreground/canary.rs`),
//! then by hand
//! `cargo test -p offhand-windows --test own_long_page -- --ignored --nocapture`.
//!
//! It makes a desktop and starts Edge on it and nowhere else, on a profile
//! of its own in a temporary folder, showing a page of 3000 rows that the
//! test wrote into that folder. Nothing comes onto the person's screen and
//! nothing is typed. The element names are the English ones.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_page_file;

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_desk::{all, find, wait_for};

/// Each button changes one thing half a second after its press, once the
/// focus it took has long been seen.
const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand long page</title></head>
<body>
  <p><button>Text</button> <button>Field</button> <button>Below</button> <button>Again</button></p>
  <p id="told">not told</p>
  <p><input type="text" aria-label="Held" value="one"></p>
  <ul></ul>
  <p id="last">the last row</p>
  <p>the end</p>
  <script>
    const does = {
      Text: () => { document.getElementById("told").textContent = "told"; },
      Field: () => { document.querySelector("input").value = "two"; },
      Below: () => { document.getElementById("last").textContent = "the very end"; },
      Again: () => { const p = document.getElementById("told"); p.replaceWith(p.cloneNode(true)); },
    };
    for (const button of document.querySelectorAll("button"))
      button.addEventListener("click", () => setTimeout(does[button.textContent], 500));
    document.querySelector("ul").innerHTML =
      Array.from({ length: 3000 }, (_, at) => "<li>row " + at + "</li>").join("");
  </script>
</body>
</html>
"##;

/// Longer than a button waits before it changes something.
const CHANGED: Duration = Duration::from_millis(900);

struct Desk {
    platform: WindowsPlatform,
    window: WindowHandle,
}

impl Desk {
    fn read(&mut self) -> RawElement {
        let started = Instant::now();
        let root = self.platform.snapshot(self.window);
        let root = root.expect("the page is read");
        let (took, held) = (started.elapsed(), all(&root).len());
        println!("TIMING: a read of {held} elements: {took:?}");
        root
    }

    fn moved(&mut self) -> bool {
        let started = Instant::now();
        let moved = self.platform.moved(self.window);
        println!("TIMING: a look: {:?}, {moved:?}", started.elapsed());
        let moved = moved.expect("the page is looked at");
        moved.expect("the page is on screen")
    }

    /// Reads the page once it shows the same in two looks in a row.
    fn at_rest(&mut self) -> RawElement {
        let root = self.read();
        let rests = wait_for(|| (!self.moved()).then_some(()));
        rests.expect("the page comes to rest");
        root
    }

    /// Whether what is on screen moved once the button `name` did its work,
    /// and the page as it reads then.
    fn after(&mut self, name: &str) -> (bool, RawElement) {
        own_desk::probe::step(&format!("the button {name}"));
        let button = find(&self.read(), Role::Button, name);
        let pressed = self.platform.act(button.handle, &ElementAction::Press);
        pressed.expect("the button is pressed");
        // The focus the press gave the button is seen here.
        sleep(Duration::from_millis(200));
        self.moved();
        sleep(CHANGED);
        let moved = self.moved();
        assert!(!self.moved(), "{name}: a second look sees the same");
        (moved, self.read())
    }
}

fn has(root: &RawElement, name: &str) -> bool {
    all(root).iter().any(|element| element.name == name)
}

fn run(platform: WindowsPlatform, window: WindowHandle) {
    let mut desk = Desk { platform, window };
    let listed = desk.platform.windows().map(|all| {
        let said = |w: offhand_core::platform::Window| (w.app, w.title, w.bounds);
        all.into_iter().map(said).collect::<Vec<_>>()
    });
    own_desk::probe::step(&format!(
        "the windows are {listed:?}; the page comes to rest"
    ));
    let root = desk.at_rest();
    own_desk::probe::step("the page is at rest");
    let told = find(&root, Role::Text, "not told");

    let (moved, root) = desk.after("Below");
    assert!(!moved, "a change off screen is not seen by a look");
    assert!(has(&root, "the very end"), "and a read sees it");
    let (moved, root) = desk.after("Field");
    assert!(moved, "what a field holds is seen");
    assert_eq!(
        find(&root, Role::TextField, "Held").value.as_deref(),
        Some("two")
    );
    let (moved, root) = desk.after("Text");
    assert!(moved && has(&root, "told"), "a text on screen is seen");
    let (moved, root) = desk.after("Again");
    assert!(moved, "another element that reads the same is seen");

    // A look ends the life of no handle, and gives out none.
    let told_again = find(&root, Role::Text, "told");
    assert!(!desk.moved());
    let still = desk.platform.element(told_again.handle);
    assert_eq!(still.expect("the text is there").name, "told");
    assert!(desk.platform.element(told.handle).is_err());
}

#[test]
#[ignore = "opens Edge on a desktop of its own: run by hand"]
fn a_look_sees_what_changed_on_screen_and_only_that() {
    own_page_file::shown(PAGE, "offhand long page", run);
}
