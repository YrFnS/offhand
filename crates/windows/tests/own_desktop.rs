//! Background mode on a desktop of offhand's own. Ignored by default; run
//! by hand with
//! `cargo test -p offhand-windows --test own_desktop -- --ignored --nocapture`.
//!
//! Each test makes a desktop, opens Character Map on it and nowhere else,
//! and acts on that window through accessibility only. Nothing here comes
//! onto the person's screen: every test reads the person's window in front
//! before and after, and it must be the same one, so a person who changes
//! windows while a test runs fails it. None presses "Copy", which would
//! write the clipboard the person's desktop shares. The element names are
//! the English ones.
//!
//! A test fails at its start, with nothing started, when a Character Map
//! is running already: `open` refuses to start a second one.

#![cfg(windows)]

mod own_desk;

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::Direction;
use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{
    CaptureTarget, ElementAction, InputEvent, OpenTarget, Platform, RawElement, Window,
};
use offhand_windows::WindowsPlatform;
use own_desk::{all, desktops, find, in_front, on_the_persons_desktop, runs, same_front, wait_for};

/// The text field of Character Map.
const FIELD: &str = "Characters to copy :";
const ADVANCED: &str = "Advanced view";

/// Held by each test: `open` starts no second Character Map while one runs.
static ALONE: Mutex<()> = Mutex::new(());

/// The open list of fonts, which can scroll.
fn font_list(root: &RawElement) -> Option<RawElement> {
    let scrolls = |element: &&RawElement| element.role == Role::List && element.capabilities.scroll;
    all(root).into_iter().find(scrolls).cloned()
}

/// A desktop of offhand's own with a Character Map open on it, the lock
/// that keeps the other tests from starting theirs, and the person's
/// window in front as it was before.
struct Own {
    platform: WindowsPlatform,
    window: Window,
    front: (usize, u32),
    _alone: MutexGuard<'static, ()>,
}

fn own() -> Own {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let front = in_front();
    let started = Instant::now();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let made = started.elapsed();
    let character_map = OpenTarget::App("Character Map".to_owned());
    platform
        .open(&character_map, 10)
        .expect("Character Map opens on the desktop of its own");
    let opened = started.elapsed();
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("charmap");
    let listed = wait_for(|| {
        let windows = platform.windows();
        let windows = windows.expect("the desktop's windows are listed");
        windows.into_iter().find(is_it)
    });
    let window = listed.expect("Character Map has a window on the desktop of its own");
    println!(
        "TIMING: desktop {:?} made in {} ms, Character Map opened after {} ms and listed after \
         {} ms",
        platform.own_desktop(),
        made.as_millis(),
        opened.as_millis(),
        started.elapsed().as_millis()
    );
    Own {
        platform,
        window,
        front,
        _alone: alone,
    }
}

impl Own {
    fn read(&mut self) -> RawElement {
        let started = Instant::now();
        let root = self.platform.snapshot(self.window.handle);
        let root = root.expect("the window on the desktop of its own is read");
        println!(
            "TIMING: snapshot of {} elements in {} ms",
            all(&root).len(),
            started.elapsed().as_millis()
        );
        root
    }

    /// Reads until `is` holds of the window.
    fn read_until(&mut self, what: &str, is: impl Fn(&RawElement) -> bool) -> RawElement {
        let read = wait_for(|| Some(self.read()).filter(&is));
        read.unwrap_or_else(|| panic!("{what}"))
    }

    /// Acts, prints how long it took, and holds the person's window in
    /// front to what it was.
    fn act(&mut self, on: &RawElement, action: ElementAction) -> Result<(), ErrorCode> {
        let started = Instant::now();
        let result = self.platform.act(on.handle, &action);
        let millis = started.elapsed().as_secs_f64() * 1000.0;
        let outcome = result.map_err(|error| error.code);
        println!(
            "TIMING: {action:?} on {:?} {:?}: {millis:.1} ms, {outcome:?}",
            on.role, on.name
        );
        self.same_front();
        outcome
    }

    fn same_front(&self) {
        same_front(self.front);
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn an_app_opened_there_is_listed_there_and_not_on_the_persons_desktop() {
    let mut own = own();
    let name = own.platform.own_desktop();
    let name = name.expect("it has a desktop").to_owned();
    assert!(desktops().contains(&name), "{name}: {:?}", desktops());

    let theirs = on_the_persons_desktop(|| {
        let person = WindowsPlatform::new(Duration::from_secs(5));
        let mut person = person.expect("UI Automation starts");
        person.windows().expect("the person's windows are listed")
    });
    assert!(!theirs.is_empty(), "the person's desktop has windows");
    let handle = own.window.handle;
    assert!(theirs.iter().all(|window| window.handle != handle));
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("charmap");
    assert!(
        !theirs.iter().any(is_it),
        "a Character Map is on their desktop"
    );

    assert_eq!(own.window.title, "Character Map");
    let opened = own.platform.started(Some("character map"));
    let app = opened.as_ref().map(|started| &started.app);
    assert_eq!(app, Some(&own.window.app), "by the name opened");
    assert_eq!(own.platform.started(None), opened, "it is the last one");
    assert_eq!(own.platform.started(Some("Paint")), None);
    assert!(!own.window.focused, "no window of that desktop is in front");
    let apps = own.platform.apps().expect("the desktop's apps are listed");
    let listed: Vec<_> = apps.iter().map(|app| app.name.as_str()).collect();
    assert_eq!(
        listed,
        ["charmap"],
        "the desktop holds what was opened there"
    );
    // A second one opens: the first is this desktop's own, and only one
    // that runs anywhere else is a reason to refuse.
    let again = OpenTarget::App("Character Map".to_owned());
    let again = own.platform.open(&again, 10);
    assert_eq!(again, Ok(()), "a second Character Map of this desktop's");
    println!(
        "RAN: {:?} is on {name}, among {} windows of the person's desktop it is not",
        own.window,
        theirs.len()
    );
    own.same_front();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn its_tree_is_read_and_accessibility_actions_take_effect_there() {
    let mut own = own();
    let before = own.read();
    let typed = |root: &RawElement| find(root, Role::TextField, FIELD).value;
    let checked = |root: &RawElement| find(root, Role::CheckBox, ADVANCED).state.checked;
    let fonts = |root: &RawElement| find(root, Role::ComboBox, "Font :");
    assert!(!find(&before, Role::Button, "Copy").state.enabled);

    // `set`.
    let field = find(&before, Role::TextField, FIELD);
    let offhand = ElementAction::SetValue("offhand".to_owned());
    assert_eq!(own.act(&field, offhand), Ok(()));
    let set = own.read();
    assert_eq!(typed(&set).as_deref().map(str::trim_end), Some("offhand"));

    // A press: "Select" puts the chosen character in the field.
    let select = find(&set, Role::Button, "Select");
    assert_eq!(own.act(&select, ElementAction::Press), Ok(()));
    let was = typed(&set);
    let pressed = own.read_until("pressing Select adds a character", |root| {
        typed(root) != was
    });

    // A toggle.
    assert_eq!(checked(&pressed), Some(false));
    let advanced = find(&pressed, Role::CheckBox, ADVANCED);
    assert_eq!(own.act(&advanced, ElementAction::Toggle), Ok(()));
    let toggled = own.read_until("the toggle checks the box", |root| {
        checked(root) == Some(true)
    });

    // `expand` opens the list of fonts, which is a window of its own.
    assert_eq!(fonts(&toggled).state.expanded, Some(false));
    assert_eq!(own.act(&fonts(&toggled), ElementAction::Expand), Ok(()));
    let open = own.read_until("expanding the fonts opens their list", |root| {
        font_list(root).is_some()
    });
    assert_eq!(fonts(&open).state.expanded, Some(true));

    // A scroll moves the list.
    let shown = |item: &&RawElement| item.role == Role::ListItem && item.bounds.is_some();
    let list = font_list(&open).expect("the list is open");
    let top = list.children.iter().find(shown).expect("an item shows");
    let down = ElementAction::Scroll {
        direction: Direction::Down,
        amount: 3,
    };
    assert_eq!(own.act(&list, down), Ok(()));
    let scrolled = own.read();
    let list = font_list(&scrolled).expect("the list stays open");
    let now_top = list.children.iter().find(shown).expect("an item shows");
    assert_ne!(now_top.name, top.name, "the list scrolled");

    // `select` chooses a font.
    assert_eq!(now_top.state.selected, Some(false));
    assert_eq!(own.act(now_top, ElementAction::Select), Ok(()));
    let chosen = now_top.name.clone();
    let selected = own.read_until("selecting an item chooses that font", |root| {
        fonts(root).value.as_deref() == Some(chosen.as_str())
    });

    // `collapse` closes the list.
    assert_eq!(own.act(&fonts(&selected), ElementAction::Collapse), Ok(()));
    let closed = own.read_until("collapsing the fonts closes their list", |root| {
        font_list(root).is_none()
    });
    assert_eq!(fonts(&closed).state.expanded, Some(false));

    // Nothing has the keyboard there, and nothing is given it.
    let field = find(&closed, Role::TextField, FIELD);
    assert_eq!(
        own.act(&field, ElementAction::Focus),
        Err(ErrorCode::Unsupported)
    );
    let focused = own.platform.focused(own.window.handle);
    assert_eq!(focused.map(|element| element.is_some()), Ok(false));
    println!("RAN: set, press, toggle, expand, scroll, select and collapse took effect");
    own.same_front();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_picture_of_its_window_holds_real_content_and_a_display_and_input_are_refused() {
    let mut own = own();
    let started = Instant::now();
    let target = CaptureTarget::Window(own.window.handle);
    let picture = own.platform.capture(target);
    let picture = picture.expect("the window on the desktop of its own is captured");
    let millis = started.elapsed().as_millis();
    let mut colours: Vec<&[u8; 3]> = picture.rgb.as_chunks::<3>().0.iter().collect();
    assert_eq!(colours.len(), (picture.width * picture.height) as usize);
    colours.sort_unstable();
    colours.dedup();
    assert!(colours.len() > 16, "{} colours", colours.len());
    println!(
        "RAN: captured {}x{} pixels of {} colours in {millis} ms",
        picture.width,
        picture.height,
        colours.len()
    );

    let display = own.platform.capture(CaptureTarget::Display(1));
    let refused = display.expect_err("a display is the person's desktop");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("the agent's own"), "{refused}");
    // A wheel of no notches: were it let through, it would post nothing.
    let wheel = InputEvent::Wheel {
        direction: Direction::Down,
        amount: 0,
    };
    let refused = own.platform.input(&wheel);
    let refused = refused.expect_err("input goes to the person's desktop");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    own.same_front();
}

/// Set for the second copy of this test program, which
/// `when_offhand_is_killed_its_apps_end_and_its_desktop_is_gone` starts.
const OTHER_COPY: &str = "OFFHAND_TEST_OWN_DESKTOP_TO_KILL";
const OTHER_HALF: &str = "the_other_copy_opens_character_map_and_waits_to_be_killed";
/// Begins the line the other copy prints once Character Map is open.
const MADE: &str = "MADE ";

#[test]
#[ignore = "the other copy's half of the test below; alone it does nothing"]
fn the_other_copy_opens_character_map_and_waits_to_be_killed() {
    if std::env::var_os(OTHER_COPY).is_none() {
        return;
    }
    let mut own = own();
    let name = own.platform.own_desktop();
    let name = name.expect("it has a desktop").to_owned();
    let apps = own.platform.apps().expect("the desktop's apps are listed");
    let pid = apps.first().expect("Character Map runs there").pid;
    println!("{MADE}{pid} {name}");
    // Killed long before this ends. A copy nobody kills ends as a platform
    // does, with its app and its desktop.
    sleep(Duration::from_secs(60));
}

/// Dropping the platform ends the job itself, so the test above never asks
/// Windows to. Here offhand is killed and drops nothing: its handles close,
/// the job's last one with them, and that alone must end the app.
#[test]
#[ignore = "starts a second copy of this test program, which makes a desktop of its own and starts Character Map on it, and kills that copy"]
fn when_offhand_is_killed_its_apps_end_and_its_desktop_is_gone() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let front = in_front();
    let this_program = std::env::current_exe().expect("a test program knows its own path");
    let mut copy = Command::new(this_program)
        .args(["--ignored", "--exact", "--nocapture", OTHER_HALF])
        .env(OTHER_COPY, "1")
        .stdout(Stdio::piped())
        .spawn()
        .expect("a test program can start a copy of itself");
    let said = BufReader::new(copy.stdout.take().expect("a piped stdout"));
    let made = said.lines().map_while(Result::ok).find_map(|line| {
        let (pid, name) = line.strip_prefix(MADE)?.split_once(' ')?;
        Some((pid.parse::<u32>().ok()?, name.to_owned()))
    });
    let Some((pid, name)) = made else {
        _ = copy.kill();
        panic!("the other copy opened no Character Map");
    };
    assert!(runs(pid), "Character Map runs before the copy is killed");
    assert!(desktops().contains(&name));

    // `TerminateProcess` on the process this test started: no clean exit.
    copy.kill().expect("the other copy is killed");
    let started = Instant::now();
    _ = copy.wait();
    let ended = wait_for(|| (!runs(pid)).then_some(()));
    if ended.is_none() {
        // Nobody sees it, and nothing else would end it.
        let pid = pid.to_string();
        _ = Command::new("taskkill").args(["/F", "/PID", &pid]).status();
    }
    assert!(ended.is_some(), "process {pid} outlived offhand");
    let gone = wait_for(|| (!desktops().contains(&name)).then_some(()));
    assert!(gone.is_some(), "{name} is still in {:?}", desktops());
    println!(
        "RAN: the copy, process {}, was killed; process {pid} ended and {name} was gone {} ms \
         later",
        copy.id(),
        started.elapsed().as_millis()
    );
    same_front(front);
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn when_the_platform_ends_its_apps_end_and_its_desktop_is_gone() {
    let mut own = own();
    let name = own.platform.own_desktop();
    let name = name.expect("it has a desktop").to_owned();
    let apps = own.platform.apps().expect("the desktop's apps are listed");
    let pid = apps.first().expect("Character Map runs there").pid;
    assert!(runs(pid), "Character Map runs before the platform ends");
    assert!(desktops().contains(&name));

    let started = Instant::now();
    let Own {
        platform, front, ..
    } = own;
    drop(platform);
    let ended = wait_for(|| (!runs(pid)).then_some(()));
    assert!(ended.is_some(), "process {pid} outlived the platform");
    let gone = wait_for(|| (!desktops().contains(&name)).then_some(()));
    assert!(gone.is_some(), "{name} is still in {:?}", desktops());
    println!(
        "RAN: process {pid} ended and {name} was gone {} ms after the platform was dropped",
        started.elapsed().as_millis()
    );
    same_front(front);
}
