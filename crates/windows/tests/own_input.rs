//! Posted input on a desktop of offhand's own: a click no accessibility
//! action performs, `type` and a plain `key`, through a background session.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_input -- --ignored --nocapture`.
//!
//! Each test makes a desktop, opens Character Map on it and nowhere else,
//! and runs lines there. Nothing here posts real input, and nothing comes
//! onto the person's screen but the watch window, in a corner, without
//! which nothing is posted: a thread on the person's desktop reads their
//! window in front and the window that has their keyboard every few
//! milliseconds from before the desktop is made until after it is gone,
//! and both must stay what they were, so a person who changes windows
//! while a test runs fails it. None presses "Copy", and Ctrl+C is refused: it
//! would write the clipboard the person's desktop shares. Each test ends
//! by holding that its Character Map ended and its desktop is gone. The
//! element names are the English ones, and the font is the one Character
//! Map starts with, whose first characters are those from U+0021.
//!
//! A test fails at its start, with nothing started, when a Character Map
//! is running already: `open` refuses to start a second one.

#![cfg(windows)]

mod own_desk;
mod own_input_guards;
mod own_input_person;
mod own_planted;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Limits, Watch};
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role, Shown};
use offhand_core::platform::{CaptureTarget, Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_windows::WindowsPlatform;
use own_desk::{all, desktops, find, in_front, runs, same_front, wait_for};
use own_input_person::{Watched, watch};
use own_planted::{MODIFIERS, plant};

/// The text field of Character Map, and the grid of its characters, which
/// offers no accessibility action and has no element for a character.
const FIELD: (Role, &str) = (Role::TextField, "Characters to copy :");
const GRID: (Role, &str) = (Role::Group, "Character Grid");
const SELECT: (Role, &str) = (Role::Button, "Select");
/// The grid's columns and rows.
const CELLS: (u32, u32) = (20, 10);

/// Held by each test: `open` starts no second Character Map while one runs.
static ALONE: Mutex<()> = Mutex::new(());

/// A background session on a desktop of offhand's own, with a Character
/// Map open there as its window, and the snapshot it last read.
struct Desk {
    platform: WindowsPlatform,
    session: Session,
    window: Window,
    number: u64,
    elements: Vec<Element>,
    front: (usize, u32),
    watched: Watched,
    _alone: MutexGuard<'static, ()>,
}

fn batch(lines: &str) -> Vec<offhand_core::actions::Command> {
    parse_batch(lines, 10).expect("the lines parse")
}

/// A desk whose desktop the person is shown, in the watch window: posted
/// input runs only then.
fn desk(limits: Limits) -> Desk {
    desk_shown(limits, true)
}

fn desk_shown(limits: Limits, shown: bool) -> Desk {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (front, watched) = (in_front(), watch());
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    if shown {
        let made = platform.show_own_desktop(&Watch::default());
        made.expect("the watch window is made");
    }
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let mut session = Session::unbound(Mode::Background, rules, limits, Actions::default())
        .on_desktop(Desktop::Own)
        .expect("background mode takes the desktop");
    let opened = session.run(&mut platform, 0, &batch("open \"Character Map\""));
    assert_eq!(opened.expect("the batch runs").stopped, None);
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("charmap");
    let listed = wait_for(|| {
        let windows = platform.windows();
        let windows = windows.expect("the desktop's windows are listed");
        windows.into_iter().find(is_it)
    });
    let window = listed.expect("Character Map has a window on the desktop of its own");
    // The window is the one these tests know, before a session acts on it.
    let root = platform.snapshot(window.handle).expect("it is read");
    let field = find(&root, FIELD.0, FIELD.1);
    assert!(field.capabilities.focus, "the field can take focus");
    println!(
        "TIMING: Character Map is open, {} elements",
        all(&root).len()
    );
    session.bind(window.handle).expect("the session had none");
    let mut desk = Desk {
        platform,
        session,
        window,
        number: 0,
        elements: Vec::new(),
        front,
        watched,
        _alone: alone,
    };
    desk.observe();
    desk
}

impl Desk {
    fn observe(&mut self) {
        let read = self.session.observe(&mut self.platform);
        let (number, snapshot) = read.expect("the window is read");
        (self.number, self.elements) = (number, snapshot.elements().to_vec());
    }

    fn element(&self, (role, name): (Role, &str)) -> &Element {
        let named = |element: &&Element| element.role == role && element.name == name;
        let found = self.elements.iter().find(named);
        found.unwrap_or_else(|| panic!("Character Map has a {role:?} named {name:?}"))
    }

    /// The field's text, as the last `observe` read it. Character Map ends
    /// it with a paragraph mark of its own.
    fn text(&self) -> String {
        let value = self.element(FIELD).value.clone().unwrap_or_default();
        value.trim_end_matches('\r').to_owned()
    }

    /// The line under the grid that names the chosen character.
    fn chosen(&self) -> &str {
        let names = |element: &&Element| element.name.starts_with("U+");
        let found = self.elements.iter().find(names);
        &found
            .expect("Character Map names the chosen character")
            .name
    }

    /// Runs `lines`, with `{field}`, `{grid}` and `{select}` as those
    /// elements' numbers, against the snapshot last read.
    fn run(&mut self, lines: &str) -> BatchResult {
        let id = |of| format!("#{}", self.element(of).id);
        let lines = lines.replace("{field}", &id(FIELD));
        let lines = lines.replace("{grid}", &id(GRID));
        let lines = lines.replace("{select}", &id(SELECT));
        let started = Instant::now();
        let ran = self
            .session
            .run(&mut self.platform, self.number, &batch(&lines));
        let ran = ran.expect("the batch runs");
        let millis = started.elapsed().as_secs_f64() * 1000.0;
        let short: String = lines.chars().take(60).collect();
        let stopped = ran.stopped.as_ref().map(|stop| stop.error.code);
        println!(
            "TIMING: {short:?}: {millis:.1} ms, stopped {stopped:?}, {:?}",
            ran.screen
        );
        same_front(self.front);
        ran
    }

    /// Observes until `is` holds, and says how long that took.
    fn until(&mut self, what: &str, is: impl Fn(&Self) -> bool) -> Duration {
        let started = Instant::now();
        let held = wait_for(|| {
            self.observe();
            is(self).then_some(())
        });
        assert!(held.is_some(), "{what}: the field holds {:?}", self.text());
        started.elapsed()
    }

    /// Ends the desktop, and holds that the person's window in front and
    /// keyboard stayed theirs throughout and that nothing is left behind.
    fn end(mut self) {
        let name = self.platform.own_desktop();
        let name = name.expect("it has a desktop").to_owned();
        let apps = self.platform.apps().expect("the desktop's apps are listed");
        let pid = apps.first().expect("Character Map runs there").pid;
        drop(self.platform);
        let ended = wait_for(|| (!runs(pid)).then_some(()));
        assert!(ended.is_some(), "process {pid} outlived the platform");
        let gone = wait_for(|| (!desktops().contains(&name)).then_some(()));
        assert!(gone.is_some(), "{name} is still in {:?}", desktops());
        let looks = self.watched.same_throughout();
        same_front(self.front);
        println!(
            "RAN: the person's front window and keyboard focus were the same in {looks} looks"
        );
    }
}

/// `count` characters: ASCII, a Latin letter with an accent, an Arabic
/// letter, a symbol, and one outside the first 65536. No line break, which
/// Character Map's window takes as a press of its default button.
fn text_of(count: usize) -> String {
    let letters = ['o', 'f', 'é', 'ع', '✓', '😀', '7', ' ', 'Z'];
    letters.iter().cycle().take(count).collect()
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn typed_text_is_read_back_exactly_and_backspace_removes_one_character() {
    let mut desk = desk(Limits::default());
    assert_eq!(desk.text(), "");
    // Without a typing target nothing is posted.
    let none = desk.run("type \"x\"").stopped.expect("no target yet");
    assert_eq!(none.error.code, ErrorCode::Refused);
    assert!(none.error.message.contains("focus #N"), "{none:?}");

    let wanted = "offhand é ع ✓ 😀";
    let typed = desk.run(&format!("focus {{field}}\ntype \"{wanted}\""));
    assert_eq!((typed.done, typed.stopped), (2, None));
    desk.until("the typed text arrives", |desk| desk.text() == wanted);

    // The target is of the snapshot it was named in, so it is named again.
    let pressed = desk.run("focus {field}\nkey backspace");
    assert_eq!((pressed.done, pressed.stopped), (2, None));
    let shorter = "offhand é ع ✓ ";
    desk.until("backspace removes one character", |desk| {
        desk.text() == shorter
    });
    let twice = desk.run("focus {field}\nkey backspace*2");
    assert_eq!(twice.stopped, None);
    desk.until("two more go", |desk| desk.text() == "offhand é ع ");
    println!("RAN: typed {wanted:?}, read it back, and three presses of backspace removed 3");
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_posted_click_chooses_a_character_by_element_and_by_point() {
    let mut desk = desk(Limits::default());
    let grid = desk.element(GRID).clone();
    assert!(!grid.capabilities.press, "the grid has no press action");
    let first = desk.chosen().to_owned();
    assert!(first.starts_with("U+0021"), "{first}");

    // By element: the click lands in the middle of the grid.
    let clicked = desk.run("click {grid}");
    assert_eq!(clicked.stopped, None);
    desk.until("the click chooses another character", |desk| {
        desk.chosen() != first
    });
    let middle = desk.chosen().to_owned();

    // By point: the third cell of the first row, as a pixel of a picture.
    let target = CaptureTarget::Window(desk.window.handle);
    let picture = desk
        .platform
        .capture(target)
        .expect("the window is captured");
    let shown = Shown {
        bounds: picture.bounds,
        width: picture.width,
        height: picture.height,
    };
    desk.session.pictured(shown);
    let place = grid.bounds.expect("the grid has a place on screen");
    let (cell_x, cell_y) = (place.width / CELLS.0, place.height / CELLS.1);
    let screen = (
        place.x + (cell_x * 5 / 2) as i32,
        place.y + (cell_y / 2) as i32,
    );
    let across = (screen.0 - shown.bounds.x) as u32 * shown.width / shown.bounds.width;
    let down = (screen.1 - shown.bounds.y) as u32 * shown.height / shown.bounds.height;
    let pointed = desk.run(&format!("click {across},{down}"));
    assert_eq!(pointed.stopped, None);
    desk.until("the click on the point chooses U+0023", |desk| {
        desk.chosen().starts_with("U+0023")
    });

    // The chosen character is the one a press of "Select" puts in the field.
    let selected = desk.run("click {select}");
    assert_eq!(selected.stopped, None);
    desk.until("Select adds the chosen character", |desk| {
        desk.text() == "#"
    });
    println!("RAN: click on the grid chose {middle:?}; click {across},{down} chose U+0023");
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_combination_acts_on_the_field_alone_and_the_next_key_holds_nothing() {
    let mut desk = desk(Limits::default());
    for (lines, holds) in [
        ("focus {field}\ntype \"abc\"", "abc"),
        ("focus {field}\nkey end shift+left backspace", "ab"),
        ("focus {field}\nkey shift+c d", "abCd"),
        // What Ctrl+A chose is written over, by a character with no Ctrl.
        ("focus {field}\nkey ctrl+a\ntype \"z\"", "z"),
    ] {
        assert_eq!(desk.run(lines).stopped, None, "{lines}");
        desk.until(lines, |desk| desk.text() == holds);
    }
    // The clipboard is the person's, and an access key presses a control
    // that nobody judged.
    let chosen = desk.chosen().to_owned();
    for refused in [
        "focus {field}\nkey ctrl+c",
        "focus {field}\nkey ctrl+v",
        "focus {field}\nkey alt+s",
        "move {grid}",
    ] {
        let ran = desk.run(refused);
        let stop = ran.stopped.unwrap_or_else(|| panic!("{refused} ran"));
        assert_eq!(stop.error.code, ErrorCode::NeedsDrive, "{refused}");
        // What a posted message would have done shows well inside this.
        sleep(Duration::from_millis(300));
        desk.observe();
        assert_eq!(desk.text(), "z", "{refused}");
        assert_eq!(desk.chosen(), chosen, "{refused}");
    }
    println!("RAN: Shift and Ctrl were held for one key each, and four lines posted nothing");
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn long_texts_arrive_whole() {
    // No look for a change after the batch: the run is the posting alone.
    let limits = Limits {
        change_looks: 0,
        ..Limits::default()
    };
    let mut desk = desk(limits);
    for count in [200, 2_000] {
        let wanted = text_of(count);
        let cleared = desk.run("set {field} \"\"");
        assert_eq!(cleared.stopped, None);
        desk.until("the field is empty", |desk| desk.text().is_empty());
        let started = Instant::now();
        let typed = desk.run(&format!("focus {{field}}\ntype \"{wanted}\""));
        let posted = started.elapsed();
        assert_eq!(typed.stopped, None);
        // The first read after the line, alone: how long it takes, and
        // whether the text is all there by then.
        desk.observe();
        let (first, at_once) = (started.elapsed(), desk.text() == wanted);
        desk.until("the whole text arrives", |desk| desk.text() == wanted);
        let (whole, messages) = (started.elapsed(), wanted.encode_utf16().count());
        let rate = count as f64 / whole.as_secs_f64();
        println!(
            "RAN: {count} characters ({messages} messages): the line returned after {posted:.0?}, \
             the first read after it ended at {first:.0?} and held the whole text: {at_once}; \
             read back exactly at {whole:.0?}, {rate:.0} characters a second"
        );
    }
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_modifier_held_in_the_apps_key_state_reaches_no_posted_key() {
    let mut desk = desk(Limits::default());
    for (name, keys) in MODIFIERS {
        let (before, chosen) = (desk.text(), desk.chosen().to_owned());
        let held = plant(desk.window.handle, keys);
        // A click with Ctrl or Shift held is another click to an app.
        for line in ["type \"ab é\"", "key backspace", "click {grid}"] {
            let stop = desk.run(&format!("focus {{field}}\n{line}")).stopped;
            let error = stop.unwrap_or_else(|| panic!("{name}: {line} ran")).error;
            assert_eq!(error.code, ErrorCode::Refused, "{name}: {error}");
            assert!(error.message.contains("modifier key"), "{name}: {error}");
            sleep(Duration::from_millis(300));
            desk.observe();
            assert_eq!(desk.text(), before, "{name}: {line}");
            assert_eq!(desk.chosen(), chosen, "{name}: {line}");
        }
        drop(held);
        // With Ctrl held, Backspace would have put a character in the field.
        let typed = desk.run("focus {field}\ntype \"ab é\"\nfocus {field}\nkey backspace");
        assert_eq!(typed.stopped, None, "{name}");
        let wanted = format!("{before}ab ");
        desk.until(name, |desk| desk.text() == wanted);
    }
    println!(
        "RAN: with Ctrl, Alt or Shift held no key and no click was posted; after it each came"
    );
    desk.end();
}
