//! A spike, not a check: does a Chromium browser work on a desktop of
//! offhand's own, where only Character Map has run? Ignored by default. Run
//! the canary first (see `foreground/canary.rs`), then by hand
//! `cargo test -p offhand-windows --test own_browser -- --ignored --nocapture`.
//!
//! It makes a desktop, starts Edge on it and nowhere else, on a profile of
//! its own in a temporary folder and with the canary's flags, showing a
//! page it wrote into that folder, and reads, presses, sets and captures
//! through the platform. `open` passes an app no arguments on that desktop,
//! so the test starts Edge itself, in a job of its own (see
//! `own_browser_edge`): no job of offhand's holds it.
//!
//! Nothing here comes onto the person's screen, posts input or reads a
//! window of theirs. A thread on their desktop watches their window in
//! front and their keyboard, and ends Edge the moment a window of it is
//! among theirs. A person who changes windows while it runs fails it.
//!
//! Whatever happens, its last line of output says what worked:
//! `SPIKE: edge_started=.. on_own_desktop=.. tree_elements=..
//! page_elements_found=../4 press=.. set=.. capture=.. front_unchanged=..`.
//! `OFFHAND_SPIKE_PICTURE` names a file to write the capture to, as a PNG.

#![cfg(windows)]

mod own_browser_edge;
mod own_desk;

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Bounds, Role, Screenshot};
use offhand_core::platform::{
    CaptureTarget, Captured, ElementAction, Platform, RawElement, Window,
};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, edge, outlived, watch};
use own_desk::{all, desktops, find, in_front, runs, same_front, wait_for};

const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand spike page</title></head>
<body>
  <h1>Offhand spike page</h1>
  <p><input type="text" aria-label="Field"></p>
  <p id="echo">field is empty</p>
  <p><button>Press me</button></p>
  <p id="told">nothing pressed</p>
  <p><a href="#">A link</a></p>
  <script>
    document.querySelector("button").addEventListener("click", () => {
      document.getElementById("told").textContent = "button was pressed";
    });
    const field = document.querySelector("input");
    field.addEventListener("input", () => {
      document.getElementById("echo").textContent = "field holds " + field.value;
    });
  </script>
</body>
</html>
"##;

const HEADING: (Role, &str) = (Role::Heading, "Offhand spike page");
const FIELD: (Role, &str) = (Role::TextField, "Field");
const BUTTON: (Role, &str) = (Role::Button, "Press me");
const LINK: (Role, &str) = (Role::Link, "A link");
const WANTED: [(Role, &str); 4] = [HEADING, FIELD, BUTTON, LINK];

/// How long the page is left to load with nothing reading the window.
const LOADED: Duration = Duration::from_secs(3);
/// Names the file the capture is written to, for a person to look at.
const PICTURE: &str = "OFFHAND_SPIKE_PICTURE";

/// What the last line says, filled in as far as the run got.
#[derive(Default)]
struct Spike {
    edge_started: bool,
    listed: bool,
    tree_elements: usize,
    found: usize,
    press: &'static str,
    set: &'static str,
    capture: bool,
}

fn has(root: &RawElement, (role, name): (Role, &str)) -> bool {
    let mut elements = all(root).into_iter();
    elements.any(|element| element.role == role && element.name == name)
}

fn found(root: &RawElement) -> usize {
    WANTED.iter().filter(|wanted| has(root, **wanted)).count()
}

fn read(platform: &mut WindowsPlatform, window: &Window) -> RawElement {
    let started = Instant::now();
    let root = platform.snapshot(window.handle);
    let root = root.expect("Edge's window on the desktop of its own is read");
    println!(
        "TIMING: snapshot of {} elements, {} of 4 of the page's, in {:.1} ms",
        all(&root).len(),
        found(&root),
        started.elapsed().as_secs_f64() * 1000.0
    );
    root
}

fn act(
    platform: &mut WindowsPlatform,
    on: &RawElement,
    action: &ElementAction,
) -> Result<(), Error> {
    let started = Instant::now();
    let acted = platform.act(on.handle, action);
    println!(
        "TIMING: {action:?} on {:?} {:?}: {:.1} ms, {:?}",
        on.role,
        on.name,
        started.elapsed().as_secs_f64() * 1000.0,
        acted.as_ref().map_err(|error| error.code)
    );
    acted
}

/// What the last line says of an action: `ok` when the platform performed
/// it and `took_effect`, `unsupported` when the platform said so.
fn outcome(acted: Result<(), Error>, took_effect: impl FnOnce() -> bool) -> &'static str {
    match acted {
        Ok(()) if took_effect() => "ok",
        Ok(()) => "fail",
        Err(error) => {
            println!("RAN: the action was not performed: {error}");
            if error.code == ErrorCode::Unsupported {
                "unsupported"
            } else {
                "fail"
            }
        }
    }
}

/// How many colours the picture holds inside `part` of the screen.
fn colours(picture: &Captured, part: Bounds) -> usize {
    let pixel = |point: i32, from: i32, points: u32, pixels: u32| {
        let at = f64::from(point - from) * f64::from(pixels) / f64::from(points.max(1));
        at.clamp(0.0, f64::from(pixels)) as usize
    };
    let (whole, width) = (picture.bounds, picture.width);
    let across = |x: i32| pixel(x, whole.x, whole.width, width);
    let down = |y: i32| pixel(y, whole.y, whole.height, picture.height);
    let (left, right) = (across(part.x), across(part.x + part.width as i32));
    let mut seen: Vec<&[u8; 3]> = Vec::new();
    for row in down(part.y)..down(part.y + part.height as i32) {
        let at = |column: usize| (row * width as usize + column) * 3;
        seen.extend(picture.rgb[at(left)..at(right)].as_chunks::<3>().0);
    }
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

/// Writes `page` to a file in `folder`, which is made anew, and gives the
/// file's `file:` address.
fn written(folder: &Path, page: &str) -> Result<String, String> {
    match std::fs::remove_dir_all(folder) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("an earlier run's folder is still there: {error}")),
    }
    let file = folder.join("page.html");
    let written = std::fs::create_dir(folder).and_then(|()| std::fs::write(&file, page));
    written.map_err(|error| format!("the temporary folder could not be written: {error}"))?;
    let address = file.display().to_string().replace('\\', "/");
    Ok(format!("file:///{}", address.replace(' ', "%20")))
}

fn run(spike: &mut Spike, job: &Job, folder: &Path) {
    let started = Instant::now();
    // When each step began, to set beside what the watch saw and when.
    let at = |what: &str| println!("AT {} ms: {what}", started.elapsed().as_millis());
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let name = platform.own_desktop();
    let name = name.expect("it has a desktop").to_owned();
    assert!(desktops().contains(&name), "{name}: {:?}", desktops());
    at("Edge is started");
    let page = written(folder, PAGE).expect("the page is written");
    let pid = edge(job, &name, folder, &page).expect("Edge starts on the desktop of its own");
    spike.edge_started = true;
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("msedge");
    // Twice the ten seconds of `wait_for`: a browser's first start on a
    // new profile is slow.
    let listed = (0..2).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows();
            let windows = windows.expect("the desktop's windows are listed");
            windows.into_iter().find(is_it)
        })
    });
    let window = listed.expect("Edge has a window on the desktop of its own");
    spike.listed = true;
    println!(
        "TIMING: Edge, process {pid}, was listed on {name} after {} ms: {window:?}",
        started.elapsed().as_millis()
    );
    println!("RAN: the desktop's apps are {:?}", platform.apps());
    sleep(LOADED);

    at("the first read");
    // Read until the page is whole, keeping the last read: an earlier
    // one's elements are gone.
    let mut root = read(&mut platform, &window);
    let patience = Instant::now() + Duration::from_secs(10);
    while found(&root) < WANTED.len() && Instant::now() < patience {
        sleep(Duration::from_millis(200));
        root = read(&mut platform, &window);
    }
    (spike.tree_elements, spike.found) = (all(&root).len(), found(&root));
    for (role, name) in WANTED.into_iter().filter(|wanted| has(&root, *wanted)) {
        let element = find(&root, role, name);
        println!(
            "OFFERS: {role:?} {name:?}, value {:?}: {:?}",
            element.value, element.capabilities
        );
    }

    at("the press");
    if has(&root, BUTTON) {
        let button = find(&root, BUTTON.0, BUTTON.1);
        let pressed = act(&mut platform, &button, &ElementAction::Press);
        spike.press = outcome(pressed, || {
            let told = (Role::Text, "button was pressed");
            wait_for(|| has(&read(&mut platform, &window), told).then_some(())).is_some()
        });
    }
    at("the set");
    let root = read(&mut platform, &window);
    if has(&root, FIELD) {
        let field = find(&root, FIELD.0, FIELD.1);
        let text = ElementAction::SetValue("offhand".to_owned());
        let set = act(&mut platform, &field, &text);
        spike.set = outcome(set, || {
            let value = |root: RawElement| find(&root, FIELD.0, FIELD.1).value;
            let mut holds = || value(read(&mut platform, &window)).as_deref() == Some("offhand");
            wait_for(|| holds().then_some(())).is_some()
        });
        let saw = has(
            &read(&mut platform, &window),
            (Role::Text, "field holds offhand"),
        );
        println!("RAN: the page's own script saw the field change: {saw}");
    }

    let page = all(&read(&mut platform, &window))
        .into_iter()
        .find(|element| element.role == Role::Document)
        .and_then(|page| page.bounds);
    at("the capture");
    let began = Instant::now();
    match platform.capture(CaptureTarget::Window(window.handle)) {
        Ok(picture) => {
            let millis = began.elapsed().as_millis();
            let whole = colours(&picture, picture.bounds);
            let of_page = page.map(|page| colours(&picture, page));
            // A window drawn blank holds a colour or two, and so does a
            // page that was not drawn inside a frame that was.
            spike.capture = whole > 16 && of_page.is_some_and(|colours| colours > 16);
            println!(
                "RAN: captured {}x{} pixels of {whole} colours, {of_page:?} of them where the \
                 page is, in {millis} ms",
                picture.width, picture.height
            );
            if let Some(file) = std::env::var_os(PICTURE) {
                let png = Screenshot::new(picture, u32::MAX).map(|shot| shot.to_png());
                let written = png.map(|png| fs::write(&file, png));
                println!("RAN: the picture was written to {file:?}: {written:?}");
            }
        }
        Err(error) => println!("RAN: the window was not captured: {error}"),
    }

    at("the job is ended");
    let began = Instant::now();
    job.end();
    let gone = wait_for(|| (!runs(pid)).then_some(())).is_some();
    println!(
        "RAN: the job was ended; process {pid} was gone ({gone}) {} ms later",
        began.elapsed().as_millis()
    );
}

#[test]
#[ignore = "makes a desktop of its own and starts Edge on it, on a profile of its own"]
fn a_browser_on_the_desktop_of_its_own_is_read_acted_on_and_captured() {
    let front = in_front();
    let folder = format!("offhand-own-browser-{}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let job = Job::new();
    let watched = watch(&job);
    let mut spike = Spike {
        press: "fail",
        set: "fail",
        ..Spike::default()
    };
    let ran = catch_unwind(AssertUnwindSafe(|| run(&mut spike, &job, &folder)));
    // However `run` ended: Edge is ended, then its folder is removed.
    job.end();
    let seen = watched.end();
    drop(job);
    let outlived = outlived(&folder);
    let removed = || (fs::remove_dir_all(&folder).is_ok() || !folder.exists()).then_some(());
    let removed = wait_for(removed).is_some();
    println!(
        "RAN: {outlived:?} processes of Edge outlived the job; the temporary folder was removed: \
         {removed}"
    );
    println!(
        "RAN: in {} looks the person's (ms since the watch began, window in front, window with \
         the keyboard) was {:?}; windows of this Edge among theirs: {:?}",
        seen.looks, seen.person, seen.ours
    );
    // Judged before the last line is printed, and failed on after it.
    let ran = ran.and_then(|()| catch_unwind(|| same_front(front)));
    let yes = |holds: bool| if holds { "yes" } else { "no" };
    println!(
        "SPIKE: edge_started={} on_own_desktop={} tree_elements={} page_elements_found={}/4 \
         press={} set={} capture={} front_unchanged={}",
        yes(spike.edge_started),
        yes(spike.listed && seen.ours.is_empty()),
        spike.tree_elements,
        spike.found,
        spike.press,
        spike.set,
        if spike.capture { "ok" } else { "fail" },
        yes(seen.person.len() == 1)
    );
    if let Err(panic) = ran {
        resume_unwind(panic);
    }
}
