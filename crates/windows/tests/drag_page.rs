//! A drag of drive mode, with the real mouse, drops an item on its target
//! on a web page that uses HTML drag and drop (issue 217). A posted drag
//! does not (`own_mouse_page`), and the agent's own desktop takes no drive
//! mode, so this is on the real desktop. It prints what the page saw.
//! Ignored by default. It moves the real pointer and presses its button, so
//! run it by hand and leave the mouse and the keyboard alone meanwhile:
//! `cargo test -p offhand-windows --test drag_page -- --ignored --nocapture`.
//!
//! It starts an Edge of its own on a new profile, in a job that ends with
//! the test, brings that window to the front and drags inside it only: from
//! an element called "Item" to one called "Target", which do nothing but say
//! what reached them. The pointer is put back where the person had it.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Drive, Limits};
use offhand_core::modes::Mode;
use offhand_core::perception::Element;
use offhand_core::platform::{Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, edge, outlived};
use own_desk::wait_for;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

/// The item is dragged with the browser's drag and drop, and the target
/// takes a drop. The line that starts "told:" holds each thing that reached
/// them, once, in the order it first came.
const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand drag</title>
<style>
  body { margin: 8px; font: 16px sans-serif } p { margin: 4px }
  div { border: 1px solid; width: 200px; height: 60px; margin: 4px; user-select: none }
</style></head>
<body>
  <p id="told">told:</p>
  <div id="item" draggable="true" role="img" aria-label="Item"></div>
  <div id="target" role="img" aria-label="Target"></div>
  <p>the end</p>
  <script>
    const by = (id) => document.getElementById(id);
    const note = (what) => {
      if (!by("told").textContent.split(" ").includes(what)) by("told").textContent += " " + what;
    };
    by("item").addEventListener("mousedown", () => note("mousedown"));
    by("item").addEventListener("dragstart", (e) => {
      e.dataTransfer.setData("text/plain", "item");
      note("dragstart");
    });
    by("target").addEventListener("dragenter", () => note("dragenter"));
    by("target").addEventListener("dragover", (e) => { e.preventDefault(); note("dragover"); });
    by("target").addEventListener("dragleave", () => note("dragleave"));
    by("target").addEventListener("drop", (e) => { e.preventDefault(); note("drop"); });
    by("item").addEventListener("dragend", () => note("dragend"));
    addEventListener("mouseup", () => note("mouseup"));
  </script>
</body>
</html>
"##;

/// The number of a snapshot of the session's window, and its elements.
fn read(session: &mut Session, platform: &mut WindowsPlatform) -> Option<(u64, Vec<Element>)> {
    let (number, snapshot) = session.observe(platform).ok()?;
    Some((number, snapshot.elements().to_vec()))
}

/// Shows the page in an Edge of `job`, on a profile in `folder`, drags on
/// it through a drive session and prints what the page saw.
fn dragged(job: &Job, folder: &Path) {
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut platform = platform.expect("UI Automation starts on a desktop");
    std::fs::create_dir_all(folder).expect("the folder is made");
    let file = folder.join("page.html");
    std::fs::write(&file, PAGE).expect("the page is written");
    let address = file.display().to_string().replace('\\', "/");
    let address = format!("file:///{}", address.replace(' ', "%20"));
    // The person's desktop, by its name.
    if let Err(why) = edge(job, "Default", folder, &address) {
        println!("NOT VERIFIED: Edge was not started: {why}");
        return;
    }
    let is_it = |window: &Window| window.title.starts_with("offhand drag");
    let listed = (0..2).find_map(|_| wait_for(|| platform.windows().ok()?.into_iter().find(is_it)));
    let window = listed.expect("Edge shows the page").handle;

    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
    // Windows does not give the front to a program in the background, as
    // this is after other tests, without a key.
    let drive = Drive {
        front_tap: true,
        ..Drive::default()
    };
    let mut session = session.with_person(&drive);
    session.bind(window).expect("the session had none");
    let whole = |elements: &[Element]| elements.iter().any(|element| element.name == "the end");
    let loaded = wait_for(|| read(&mut session, &mut platform).filter(|(_, all)| whole(all)));
    let (number, _) = loaded.expect("the whole page is read");
    let front = parse_batch("window front", 10).expect("the line parses");
    let came = session.run(&mut platform, number, &front);
    if let Some(stop) = came.expect("the batch runs").stopped {
        let why = stop.error;
        println!("NOT VERIFIED: Edge did not come to the front, so nothing was dragged: {why}");
        return;
    }

    let (number, elements) = read(&mut session, &mut platform).expect("the window is read");
    let id = |name: &str| {
        let named = elements.iter().find(|element| element.name == name);
        named.unwrap_or_else(|| panic!("the page has {name:?}")).id
    };
    let line = format!("drag #{} #{}", id("Item"), id("Target"));
    let batch = parse_batch(&line, 10).expect("the line parses");
    let began = Instant::now();
    let ran = session.run(&mut platform, number, &batch);
    let took = began.elapsed().as_millis();
    let stopped = ran.expect("the batch runs").stopped;
    let went = match stopped {
        None => "ran".to_owned(),
        Some(stop) => format!("stopped: {}", stop.error),
    };

    // The page says how a drag ended, or that the button came up with none.
    let mut told = String::new();
    wait_for(|| {
        let (_, elements) = read(&mut session, &mut platform)?;
        let line = elements.iter().find_map(|e| e.name.strip_prefix("told:"));
        line?.clone_into(&mut told);
        let saw = |what: &str| told.split(' ').any(|said| said == what);
        (saw("dragend") || saw("mouseup")).then_some(())
    });
    let drop = if told.split(' ').any(|said| said == "drop") {
        "yes"
    } else {
        "NO"
    };
    println!(
        "RAN: a drag of drive mode on a page with HTML drag and drop, drop: {drop}. The page \
         saw, each once and in this order:{told}. The batch {went}, in {took} ms with its look \
         at the window after."
    );
    assert_eq!(drop, "yes", "the page saw no drop:{told}");
}

#[test]
#[ignore = "starts Edge on a profile of its own on the real desktop and drags on its page with the real mouse"]
fn a_drag_with_the_real_mouse_drops_an_item_on_its_target_on_a_page() {
    let name = format!("offhand-drag-page-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let mut home = POINT::default();
    // SAFETY: `home` is a live `POINT`, which the call fills in.
    let had = unsafe { GetCursorPos(&raw mut home) }.is_ok();
    let job = Job::new();
    let ran = catch_unwind(AssertUnwindSafe(|| dragged(&job, &folder)));
    if had {
        // SAFETY: the call takes two numbers and no pointer.
        _ = unsafe { SetCursorPos(home.x, home.y) };
    }
    job.end();
    assert_eq!(outlived(&folder), Some(0), "no Edge of the test is left");
    _ = wait_for(|| std::fs::remove_dir_all(&folder).ok());
    ran.unwrap_or_else(|failed| resume_unwind(failed));
}
