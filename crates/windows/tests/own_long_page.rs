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

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, Window, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, edge, outlived};
use own_desk::{all, find, in_front, same_front, wait_for};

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
  <p id="last">the end</p>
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

fn run(job: &Job, folder: &Path) {
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let name = platform.own_desktop().expect("it has a desktop").to_owned();
    std::fs::create_dir_all(folder).expect("the folder is made");
    let file = folder.join("page.html");
    std::fs::write(&file, PAGE).expect("the page is written");
    let address = file.display().to_string().replace('\\', "/");
    let page = format!("file:///{}", address.replace(' ', "%20"));
    edge(job, &name, folder, &page).expect("Edge starts on the desktop of its own");
    let is_it = |window: &Window| window.title.starts_with("offhand long page");
    let listed = (0..2).find_map(|_| wait_for(|| platform.windows().ok()?.into_iter().find(is_it)));
    let window = listed.expect("Edge shows the page").handle;
    let mut desk = Desk { platform, window };
    let whole = wait_for(|| has(&desk.read(), "the end").then_some(()));
    whole.expect("the whole page is in the tree");
    let root = desk.at_rest();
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
    let front = in_front();
    let folder = std::env::temp_dir().join(format!("offhand-long-page-{}", std::process::id()));
    let job = Job::new();
    let ran = catch_unwind(AssertUnwindSafe(|| run(&job, &folder)));
    job.end();
    assert_eq!(outlived(&folder), Some(0), "no Edge of the test is left");
    _ = wait_for(|| std::fs::remove_dir_all(&folder).ok());
    ran.unwrap_or_else(|failed| resume_unwind(failed));
    same_front(front);
}
