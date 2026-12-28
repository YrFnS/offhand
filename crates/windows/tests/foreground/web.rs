//! A web page through `WindowsPlatform`: read as part of its browser's
//! window like any other content, and acted on. Run the canary first (see
//! `canary`), then
//! `cargo test -p offhand-windows --test foreground web:: -- --ignored --nocapture`.
//!
//! Each test starts an Edge of its own on a new profile (`apps::edge`),
//! reads and acts on that one window, found by its process, through
//! accessibility only, and stops it. The page is the text below: it names
//! no network address. A browser that has been read once keeps its pages in
//! its tree, so each test that looks at a first read starts a new Edge.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;

use crate::apps::{self, Started};

const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand test page</title></head>
<body>
  <h1>Offhand test page</h1>
  <p><a href="#">First link</a> <a href="#">Second link</a></p>
  <p><button>Press me</button></p>
  <p id="told">nothing pressed</p>
  <p><input type="text" id="field" aria-label="Field"></p>
  <p id="echo">field is empty</p>
  <p><label><input type="checkbox"> Check me</label></p>
  <ul id="items"></ul>
  <script>
    const told = document.getElementById("told");
    for (const pressable of document.querySelectorAll("a, button")) {
      pressable.addEventListener("click", () => { told.textContent = "pressed " + pressable.textContent; });
    }
    const field = document.getElementById("field");
    const echo = document.getElementById("echo");
    field.addEventListener("input", () => { echo.textContent = "field holds " + field.value; });
    const items = document.getElementById("items");
    for (let item = 1; item <= 30; item++) {
      items.appendChild(document.createElement("li")).textContent = "Item " + item;
    }
  </script>
</body>
</html>
"##;

/// How long the page is left to load with nothing reading the window, so
/// that a read without the page is not a read of a page still loading.
const LOADED: Duration = Duration::from_secs(3);
/// How long after an action the window in front is looked at.
const SETTLE: Duration = Duration::from_millis(300);

/// A platform that has listed the windows, and so knows `edge`'s.
fn platform() -> WindowsPlatform {
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut platform = platform.expect("UI Automation starts on a desktop");
    platform.windows().expect("the open windows can be listed");
    platform
}

fn read(platform: &mut WindowsPlatform, edge: &Started) -> RawElement {
    let window = WindowHandle(edge.window.0 as usize as u64);
    let root = platform.snapshot(window);
    root.expect("the window of the Edge this test started can be read")
}

fn all(root: &RawElement) -> Vec<&RawElement> {
    let mut found = vec![root];
    for child in &root.children {
        found.extend(all(child));
    }
    found
}

fn find<'a>(root: &'a RawElement, role: Role, name: &str) -> Option<&'a RawElement> {
    let named = |element: &&RawElement| element.role == role && element.name == name;
    all(root).into_iter().find(named)
}

/// The page, when the read holds it.
fn page(root: &RawElement) -> Option<&RawElement> {
    let document = |element: &&RawElement| element.role == Role::Document;
    all(root).into_iter().find(document)
}

fn started() -> Option<Started> {
    let edge = apps::edge(PAGE);
    edge.map_err(|why| println!("NOT VERIFIED: Edge was not started: {why}"))
        .ok()
}

#[test]
#[ignore = "starts Edge on a profile of its own on the real desktop"]
fn measures_the_reads_until_a_page_appears() {
    let _alone = crate::alone();
    let Some(edge) = started() else { return };
    sleep(LOADED);
    let mut platform = platform();
    // One read for each snapshot, so that each line is one read.
    platform.set_page_reads(1, Duration::ZERO);
    let mut first = None;
    for number in 1..=4 {
        let began = Instant::now();
        let root = read(&mut platform, &edge);
        let millis = began.elapsed().as_secs_f64() * 1000.0;
        let of_page = page(&root).map(|page| all(page).len());
        assert_eq!(root.state.page_unread, of_page.is_none(), "read {number}");
        println!(
            "read {number}: {millis:.1} ms, {} elements, of the page: {of_page:?}",
            all(&root).len()
        );
        first = first.or(of_page.map(|_| number));
    }
    match first {
        Some(first) => println!("RAN: read {first} was the first that held the page"),
        None => println!("RAN: none of 4 reads, one right after the other, held the page"),
    }
}

#[test]
#[ignore = "starts Edge on a profile of its own on the real desktop"]
fn a_page_is_in_the_first_snapshot_of_its_window() {
    let _alone = crate::alone();
    let Some(edge) = started() else { return };
    sleep(LOADED);
    let mut platform = platform();
    let began = Instant::now();
    let root = read(&mut platform, &edge);
    let millis = began.elapsed().as_secs_f64() * 1000.0;

    let page = page(&root).expect("the first snapshot holds the page");
    let has =
        |role, name: &str| find(page, role, name).unwrap_or_else(|| panic!("a {role:?} {name:?}"));
    has(Role::Heading, "Offhand test page");
    assert!(has(Role::Link, "First link").capabilities.press);
    assert!(has(Role::Link, "Second link").capabilities.press);
    assert!(has(Role::Button, "Press me").capabilities.press);
    has(Role::Text, "nothing pressed");
    let field = has(Role::TextField, "Field");
    assert!(field.capabilities.set_value);
    assert_eq!(field.value.as_deref(), Some(""));
    let check = has(Role::CheckBox, "Check me");
    assert_eq!(
        (check.capabilities.press, check.state.checked),
        (true, Some(false))
    );
    let list = all(page)
        .into_iter()
        .find(|element| element.role == Role::List);
    let items = &list.expect("the page has a list").children;
    assert_eq!(items.len(), 30);
    assert!(items.iter().all(|item| item.role == Role::ListItem));
    assert_eq!(
        (items[0].name.as_str(), items[29].name.as_str()),
        ("Item 1", "Item 30")
    );
    println!(
        "RAN: the first snapshot of the window held the page: {millis:.1} ms, {} elements, {} of \
         them of the page",
        all(&root).len(),
        all(page).len()
    );
}

/// Acts on `on`. False when the window was behind another and the window
/// in front is another one afterwards.
fn act(
    platform: &mut WindowsPlatform,
    edge: &Started,
    on: &RawElement,
    action: &ElementAction,
) -> bool {
    let behind = !apps::in_front(edge.window);
    let before = apps::foreground();
    let done = platform.act(on.handle, action);
    done.unwrap_or_else(|error| panic!("{action:?} on {:?} {:?}: {error}", on.role, on.name));
    if behind {
        sleep(SETTLE);
    }
    !behind || apps::foreground() == before
}

/// Reads the page again until `holds` is true of it.
fn until(
    platform: &mut WindowsPlatform,
    edge: &Started,
    what: &str,
    holds: impl Fn(&RawElement) -> bool,
) {
    let held = apps::wait_for(Duration::from_secs(5), || {
        holds(&read(platform, edge)).then_some(())
    });
    assert!(held.is_some(), "{what}");
}

/// Presses the button, a link and the check box of the page and sets its
/// field to `text`, each read back from what the page shows afterwards.
/// False when the window in front changed at one of them (see `act`).
fn acts_on_the_page(platform: &mut WindowsPlatform, edge: &Started, text: &str) -> bool {
    let get = |root: &RawElement, role, name: &str| {
        let found = find(root, role, name).cloned();
        found.unwrap_or_else(|| panic!("the page has a {role:?} {name:?}"))
    };
    let told = |told: &'static str| move |root: &RawElement| find(root, Role::Text, told).is_some();
    let mut stayed = true;

    for (role, name, tells) in [
        (Role::Button, "Press me", "pressed Press me"),
        (Role::Link, "First link", "pressed First link"),
    ] {
        let root = read(platform, edge);
        assert!(!told(tells)(&root), "the page does not say {tells:?} yet");
        stayed &= act(
            platform,
            edge,
            &get(&root, role, name),
            &ElementAction::Press,
        );
        until(
            platform,
            edge,
            "the page says what was pressed",
            told(tells),
        );
    }

    let root = read(platform, edge);
    let field = get(&root, Role::TextField, "Field");
    stayed &= act(
        platform,
        edge,
        &field,
        &ElementAction::SetValue(text.to_owned()),
    );
    let echo = format!("field holds {text}");
    until(
        platform,
        edge,
        "the field holds the text, and the page saw it change",
        |root| {
            let value = get(root, Role::TextField, "Field").value;
            value.as_deref() == Some(text) && find(root, Role::Text, &echo).is_some()
        },
    );

    let root = read(platform, edge);
    let check = get(&root, Role::CheckBox, "Check me");
    stayed &= act(platform, edge, &check, &ElementAction::Press);
    until(platform, edge, "the check box changes", |root| {
        get(root, Role::CheckBox, "Check me").state.checked != check.state.checked
    });
    stayed
}

#[test]
#[ignore = "starts Edge on a profile of its own and a Character Map on the real desktop"]
fn acts_on_a_page_in_front_and_behind() {
    let _alone = crate::alone();
    let Some(edge) = started() else { return };
    sleep(LOADED);
    let mut platform = platform();
    let done = "a button, a link and a check box pressed and a field set on the page";

    if apps::in_front(edge.window) {
        acts_on_the_page(&mut platform, &edge, "offhand in front");
        println!("RAN: {done}, in the window in front");
    } else {
        println!("NOT VERIFIED: acting on a page in the window in front: Windows left Edge behind");
    }
    let mut cover = None;
    if apps::behind(edge.window, &mut cover) {
        let stayed = acts_on_the_page(&mut platform, &edge, "offhand behind");
        assert!(stayed, "the window in front stays");
        println!("RAN: {done}, behind the window in front, which stayed in front");
    } else {
        println!("NOT VERIFIED: acting on a page behind the window in front: Edge stayed in front");
    }
}

/// How often the page behind is acted on in one run, to see whether the
/// window in front ever changes (issue 214): it did once, in one of two runs.
const ROUNDS: usize = 20;

#[test]
#[ignore = "starts Edge on a profile of its own and Character Maps on the real desktop"]
fn the_window_in_front_stays_while_a_page_behind_is_acted_on_again_and_again() {
    let _alone = crate::alone();
    let Some(edge) = started() else { return };
    sleep(LOADED);
    let mut platform = platform();
    let began = Instant::now();
    let (mut behind, mut kept, mut cover) = (0, 0, None);
    for round in 1..=ROUNDS {
        // A round that brought Edge forward leaves it there, so each begins
        // by getting it behind, as the first does.
        if !apps::behind(edge.window, &mut cover) {
            continue;
        }
        behind += 1;
        if acts_on_the_page(&mut platform, &edge, &format!("offhand round {round}")) {
            kept += 1;
        } else {
            let came = apps::in_front(edge.window);
            println!("round {round}: the window in front changed; it is now Edge: {came}");
        }
    }
    println!(
        "RAN: the window in front stayed in {kept} of {behind} rounds of a button, a link and a \
         check box pressed and a field set on a page behind it; they took {:.1} s",
        began.elapsed().as_secs_f64()
    );
    if behind < ROUNDS {
        let not = ROUNDS - behind;
        println!("NOT VERIFIED: {not} of {ROUNDS} rounds: Edge stayed in front before them");
    }
    assert_eq!(kept, behind, "the window in front stays");
}
