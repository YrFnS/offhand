//! Reads the windows of stock GTK 3 programs on a real X server, through
//! the accessibility bus of a session of the tests' own. Ignored by
//! default; `platform_tests` says how to run them and what they need, and
//! these need `xwininfo` too (Debian: `x11-utils`).
//!
//! Each test starts a window manager, when the display has none, and the
//! demo programs it reads, and stops them by the ids it started them
//! under. Nothing is done to a window but for one: the test of the
//! password field writes a text into a demo's own entry, through the
//! accessibility bus, so that there is a value that must not come out.

use std::process::Command;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{Platform, RawElement, Window};

use crate::LinuxPlatform;
use crate::a11y_bus::{self, Named};
use crate::atspi::{self, Fact, Node};
use crate::bus::{Bus, read};
use crate::frame::{self, Shown};
use crate::platform_tests::{
    PATIENCE, platform, required, settled, start_with, turn, wait_for, window_manager,
};
use crate::tree_tests::flat;

const FACTORY: &str = "gtk3-widget-factory";
const DEMO: &str = "gtk3-demo";

/// The window `pick` picks, once two listings in a row agree on it and its
/// app shows it on the accessibility bus, with its elements.
pub(crate) fn shown(
    platform: &mut LinuxPlatform,
    pick: impl Fn(&Window) -> bool,
) -> (Window, RawElement) {
    let listed = settled(platform, pick);
    let window = listed.expect("the demo's window is listed, the same in two listings");
    let mut refused = None;
    let read = wait_for(|| {
        let read = platform.snapshot(window.handle);
        read.map_err(|error| refused = Some(error)).ok()
    });
    let tree = read.unwrap_or_else(|| panic!("the window is read: {refused:?}"));
    (window, tree)
}

/// What `xwininfo` prints of the X window `id`, with its place in the tree
/// of windows. None when the program is not there.
fn xwininfo_of(id: &str) -> Option<String> {
    let asked = ["-tree", "-stats", "-id", id];
    let printed = Command::new("xwininfo").args(asked).output();
    Some(String::from_utf8_lossy(&printed.ok()?.stdout).into_owned())
}

/// Where `xwininfo` says the window is: what the app draws in, or, with
/// `frame`, the window the window manager put around that, which is the
/// one of its ancestors that the root window holds.
fn xwininfo(window: &Window, frame: bool) -> Option<Bounds> {
    let mut id = window.handle.0.to_string();
    let printed = loop {
        let printed = xwininfo_of(&id)?;
        let named = |label: &str| {
            let after = |line: &str| line.trim().strip_prefix(label).map(str::to_owned);
            let rest = printed.lines().find_map(after)?;
            rest.split_whitespace().next().map(str::to_owned)
        };
        let (root, parent) = (named("Root window id:")?, named("Parent window id:")?);
        if !frame || parent == root {
            break printed;
        }
        id = parent;
    };
    let number = |label: &str| {
        let mut lines = printed.lines();
        let line = lines.find(|line| line.trim().starts_with(label))?;
        line.rsplit(' ').next()?.parse::<i32>().ok()
    };
    Some(Bounds {
        x: number("Absolute upper-left X:")?,
        y: number("Absolute upper-left Y:")?,
        width: u32::try_from(number("Width:")?).ok()?,
        height: u32::try_from(number("Height:")?).ok()?,
    })
}

/// Holds the frame the app gives to the place `xwininfo` gives.
fn placed(tree: &RawElement, window: &Window, frame: bool) {
    let Some(place) = xwininfo(window, frame) else {
        assert!(!required(), "xwininfo is not there to compare places with");
        println!("NOT VERIFIED: the frame's place: xwininfo is not installed");
        return;
    };
    assert_eq!(tree.bounds, Some(place), "frame {frame}");
    let title = &window.title;
    println!("RAN: the frame of {title:?} is where xwininfo says: {place:?}");
}

/// Holds an element with `role` and `name` to be there in each of
/// `states`: whether it is enabled, and whether it is checked. How many
/// more a version of the demo has is not held.
fn said(all: &[&RawElement], role: Role, name: &str, states: &[(bool, Option<bool>)]) {
    let is = |one: &&&RawElement| one.role == role && one.name == name;
    let state = |one: &&RawElement| (one.state.enabled, one.state.checked);
    let said: Vec<_> = all.iter().filter(is).map(state).collect();
    for state in states {
        assert!(said.contains(state), "no {name} is {state:?}: {said:?}");
    }
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display"]
fn a_window_is_read_with_its_buttons_fields_boxes_and_its_place() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let _factory = start_with(FACTORY, &[]);
    let (window, tree) = shown(&mut platform, |window| window.app == FACTORY);
    assert_eq!(tree.role, Role::Window);
    // This window draws its own frame: the two places are one.
    placed(&tree, &window, false);
    placed(&tree, &window, true);

    let all = flat(&tree);
    let button = all.iter().find(|one| one.name == "link button");
    let button = button.expect("the button named `link button`");
    assert_eq!((button.role, button.state.checked), (Role::Button, None));
    assert!(button.state.enabled && button.capabilities.press && button.capabilities.focus);
    assert!(button.bounds.is_some() && button.value.is_none());
    // A button that stays down is a button that is checked or not.
    let both = [
        (false, Some(false)),
        (false, Some(true)),
        (true, Some(false)),
        (true, Some(true)),
    ];
    said(&all, Role::Button, "togglebutton", &both);

    // Greyed and not, each mixed, not checked and checked.
    let six = [
        (false, None),
        (false, Some(false)),
        (false, Some(true)),
        (true, None),
        (true, Some(false)),
        (true, Some(true)),
    ];
    said(&all, Role::CheckBox, "checkbutton", &six);
    said(&all, Role::RadioButton, "radiobutton", &six);
    let boxes = all.iter().filter(|one| one.role == Role::CheckBox);
    let pressed = |one: &&RawElement| one.capabilities.toggle && one.capabilities.press;
    assert!(boxes.clone().all(pressed));

    let fields = all.iter().filter(|one| one.role == Role::TextField);
    let holds_entry = |one: &&&RawElement| one.value.as_deref() == Some("entry");
    let entries: Vec<_> = fields.filter(holds_entry).collect();
    // One that is greyed and one that is not, in the version this ran on.
    assert!(entries.iter().any(|one| !one.state.enabled));
    let entry = entries.iter().find(|one| one.state.enabled);
    let entry = entry.expect("a field that holds `entry` and is not greyed");
    assert!(entry.capabilities.set_value && entry.capabilities.focus && !entry.state.password);
    let sliders = all.iter().filter(|one| one.role == Role::Slider);
    let at_fifty = |one: &&RawElement| one.value.as_deref() == Some("50");
    assert!(sliders.clone().any(at_fifty));
    let combos = all.iter().filter(|one| one.role == Role::ComboBox);
    assert!(combos.clone().any(|one| one.name == "Left"));
    println!(
        "RAN: {FACTORY}: {} elements, {} check boxes, {} fields, {} sliders, {} combo boxes",
        all.len(),
        boxes.count(),
        all.iter().filter(|one| one.role == Role::TextField).count(),
        sliders.count(),
        combos.count()
    );

    let mut fastest = Duration::MAX;
    for _ in 0..5 {
        let began = Instant::now();
        let again = platform.snapshot(window.handle);
        let again = again.expect("the window is read again");
        fastest = fastest.min(began.elapsed());
        // The same window; how many elements it has a moment later is
        // the demo's to say.
        assert_eq!((again.role, &again.name), (tree.role, &tree.name));
    }
    let count = all.len();
    println!("RAN: one read of its {count} elements took {fastest:?} at best of 5");
}

/// What the rule of `frame` says of a window of `process` titled `title`
/// that draws in `inner`, with the connection it asked over.
fn frame_of(title: &str, process: u32, inner: Bounds, outer: Bounds) -> (Bus, Result<Node, Error>) {
    let (mut bus, _) = a11y_bus::open(&Named::read(None), PATIENCE).expect("the bus");
    let window = Shown {
        title: title.to_owned(),
        inner,
        outer,
        alone: true,
    };
    let found = frame::find(&mut bus, process, &window, || Ok(true));
    (bus, found)
}

/// Writes `text` into the first element below the frame titled `title`
/// that takes a text, through the accessibility bus: the test's own call.
fn write(title: &str, process: u32, window: &Window, text: &str) {
    let inner = window.bounds;
    let outer = xwininfo(window, true).unwrap_or(inner);
    let (mut bus, frame) = frame_of(title, process, inner, outer);
    let mut level: Vec<Node> = vec![frame.expect("the demo's frame")];
    while !level.is_empty() {
        for node in &level {
            let editable = "org.a11y.atspi.EditableText";
            let (app, path) = (node.app.as_str(), node.path.as_str());
            let set = bus.method(app, path, editable, "SetTextContents", &text);
            let set = bus.answers(&[set.expect("a call")]).expect("an answer");
            if read::<bool>(&set[0]) == Some(true) {
                return;
            }
        }
        let mut asked = Vec::new();
        for node in &level {
            asked.push(atspi::ask(&mut bus, node, Fact::Children).unwrap());
        }
        let answers = bus.answers(&asked).expect("the children");
        level = answers.iter().flat_map(atspi::nodes).collect();
    }
    panic!("nothing below {title:?} takes a text");
}

#[test]
#[ignore = "starts a window manager and two GTK demos on the X display"]
fn a_list_is_read_and_the_value_of_a_password_field_is_not() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);

    let lists = start_with(DEMO, &["--run=listbox"]);
    let (window, tree) = shown(&mut platform, |window| window.title == "List Box");
    // The window manager's frame is around this window, and the app gives
    // the place of that.
    placed(&tree, &window, true);
    let all = flat(&tree);
    let list = all.iter().find(|one| one.role == Role::List);
    let list = list.expect("the list of the demo");
    let is_row = |row: &&RawElement| row.role == Role::ListItem;
    let rows = list.children.iter().filter(is_row).count();
    assert!(rows > 1 && list.state.enabled && list.bounds.is_some());
    let count = all.len();
    println!("RAN: {DEMO} listbox: a list of {rows} rows, {count} elements");
    drop(lists);

    let entries = start_with(DEMO, &["--run=entry_buffer"]);
    let title = "Entry Buffer";
    let (window, _) = shown(&mut platform, |window| window.title == title);
    // A window of that process and title that is somewhere else is not
    // taken for the demo's frame.
    let beside = |place: Bounds| Bounds {
        x: place.x + 7,
        ..place
    };
    let inner = window.bounds;
    let outer = xwininfo(&window, true).unwrap_or(inner);
    let (_, refused) = frame_of(title, entries.0.id(), beside(inner), beside(outer));
    let refused = refused.expect_err("the frame is at another place");
    assert_eq!(refused.code, ErrorCode::Unsupported, "{refused:?}");
    let said = &refused.message;
    assert!(said.contains("is at another place"), "{said}");
    println!("RAN: the frame titled {title:?} is not taken for a window 7 pixels beside it");
    // The demo's two fields show one text, and one of them hides it.
    let secret = "offhand-test-secret";
    write(title, entries.0.id(), &window, secret);
    let tree = platform.snapshot(window.handle);
    let tree = tree.expect("the window is read");
    let all = flat(&tree);
    let is_field = |one: &&&RawElement| one.role == Role::TextField;
    let (hidden, plain): (Vec<_>, Vec<_>) = all
        .iter()
        .filter(is_field)
        .partition(|one| one.state.password);
    // The text is in each field that shows it and nowhere else in what was
    // read, however many fields a version of the demo has.
    assert!(!plain.is_empty() && !hidden.is_empty());
    let shows = |one: &&&RawElement| one.value.as_deref() == Some(secret);
    let showing = plain.iter().filter(shows).count();
    assert!(showing > 0, "no field shows the text");
    let read = format!("{tree:?}");
    assert_eq!(read.matches(secret).count(), showing);
    println!("RAN: the field that shows its text gives it, and the password field gives none");
    // What a toolkit puts inside a password field is marked as the field.
    let inside: Vec<_> = hidden.iter().flat_map(|one| flat(one)).collect();
    let marked = |one: &&RawElement| one.state.password && one.value.is_none();
    assert!(inside.iter().all(marked));
    let below = inside.len() - hidden.len();
    println!("RAN: the password field has {below} elements inside it, each marked as it is");
}

/// Sends the signal `name` to the process `process`, one this test started.
fn signal(name: &str, process: u32) {
    let process = process.to_string();
    let sent = Command::new("kill").args([name, &process]).status();
    assert!(sent.expect("kill runs").success(), "kill {name}");
}

/// A halted process, which runs again when the test ends, however it ends.
struct Halted(u32);

impl Drop for Halted {
    fn drop(&mut self) {
        signal("-CONT", self.0);
    }
}

#[test]
#[ignore = "starts a window manager and two GTK demos on the X display, and halts one"]
fn an_app_that_hangs_ends_the_read_of_its_window_and_of_no_other() {
    let _turn = turn();
    let limit = Duration::from_millis(1500);
    let mut platform = LinuxPlatform::new(limit).expect("an X server answers at DISPLAY");
    let _window_manager = window_manager(&mut platform);
    let hung = start_with(FACTORY, &[]);
    let _other = start_with(DEMO, &["--run=entry_buffer"]);
    let (stuck, _) = shown(&mut platform, |window| window.app == FACTORY);
    let (fine, _) = shown(&mut platform, |window| window.title == "Entry Buffer");
    // Halted, the app answers nothing; the X server still answers for it.
    let halted = Halted(hung.0.id());
    signal("-STOP", halted.0);

    let began = Instant::now();
    let failed = platform.snapshot(stuck.handle);
    let failed = failed.expect_err("a halted app answers nothing");
    let took = began.elapsed();
    assert_eq!(failed.code, ErrorCode::Io, "{failed:?}");
    let silent = "no answer within 1500 ms (limits.request_millis)";
    assert!(failed.message.contains(silent), "{}", failed.message);
    assert!(took >= limit && took < limit * 3, "{took:?}");
    let began = Instant::now();
    let read = platform.snapshot(fine.handle);
    read.expect("the window of the app that runs is read");
    let other = began.elapsed();
    assert!(other < limit, "{other:?}");
    println!("RAN: the halted app's window ended with io after {took:?}, the other in {other:?}");

    drop(halted);
    let read = platform.snapshot(stuck.handle);
    read.expect("the app runs again and its window is read");
}
