//! Real mouse and keyboard input on the real desktop. Ignored by default;
//! run by hand, with a person at the desk who leaves the mouse and the
//! keyboard alone for the few seconds it takes:
//! `cargo test -p offhand-windows --test input -- --ignored --nocapture`.
//!
//! Each test starts its own Character Map (see `common`) and brings it to
//! the front as a drive session does (`common/front.rs`): where Windows
//! refuses the front, `window front` presses and lets go of Ctrl once, in
//! whatever window is in front then. After that the test posts input only
//! through `Hands`, which posts nothing unless that window is the one in
//! front at that moment, moves the pointer only into its rectangle and
//! presses a button or turns the wheel only while the pointer is there.
//! When the test ends, however it ends, every key and button it pressed is
//! released and the pointer is back where the person had it. A test that
//! could not post says `NOT VERIFIED` and one that did `RAN`, both with how
//! `window front` went and what was in front before it.
//!
//! No test presses "Copy", presses Enter, clicks the right button or types
//! a control character, so the clipboard is neither read nor written. The
//! element names are the English ones.

#![cfg(windows)]

mod common;

use std::thread::sleep;
use std::time::{Duration, Instant};

use common::front::{brought_forward, in_front_now, in_its_place};
use common::{
    CharacterMap, FIELD, act, all, desktop, find, in_front, read, start, wait_for, windows,
};
use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::config::Drive;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{
    ElementAction, InputEvent, InputKey, Modifier, Platform, RawElement, WindowHandle,
};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CMONITORS, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetCursorPos,
};

/// Why a test stopped posting: its window was no longer the one to post to.
type Stopped = String;

fn pointer() -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: `point` is a live `POINT`, which the call fills in.
    unsafe { GetCursorPos(&raw mut point) }.expect("Windows says where the pointer is");
    (point.x, point.y)
}

fn holds(bounds: Bounds, (x, y): (i32, i32)) -> bool {
    let within = |at: i32, start: i32, size: u32| {
        (0..i64::from(size)).contains(&(i64::from(at) - i64::from(start)))
    };
    within(x, bounds.x, bounds.width) && within(y, bounds.y, bounds.height)
}

fn middle(of: &RawElement) -> (i32, i32) {
    let bounds = of.bounds.expect("the element has a place on screen");
    let half = |start: i32, size: u32| start + i32::try_from(size / 2).expect("a size on screen");
    (half(bounds.x, bounds.width), half(bounds.y, bounds.height))
}

/// The hands of one test. See the top of the file for what they will not do.
struct Hands<'a> {
    platform: &'a mut WindowsPlatform,
    window: WindowHandle,
    /// The window's rectangle when the test began.
    bounds: Bounds,
    /// Where the person had the pointer.
    home: (i32, i32),
    moved: bool,
    /// The release owed for each key or button still down.
    owed: Vec<InputEvent>,
}

impl Hands<'_> {
    fn post(&mut self, event: InputEvent) -> Result<(), Stopped> {
        if let Some(front) = in_its_place(self.platform, self.window) {
            return Err(format!("{front} was in front for {event:?}"));
        }
        let inside = match &event {
            InputEvent::PointerMove { x, y } => holds(self.bounds, (*x, *y)),
            InputEvent::ButtonDown(_) | InputEvent::Wheel { .. } => holds(self.bounds, pointer()),
            InputEvent::ButtonUp(_)
            | InputEvent::KeyDown(_)
            | InputEvent::KeyUp(_)
            | InputEvent::Text(_) => true,
        };
        if !inside {
            return Err(format!("{event:?} would act outside Character Map"));
        }
        if let InputEvent::KeyDown(key) = &event {
            self.owed.push(InputEvent::KeyUp(*key));
        }
        if let InputEvent::ButtonDown(button) = &event {
            self.owed.push(InputEvent::ButtonUp(*button));
        }
        self.moved |= matches!(event, InputEvent::PointerMove { .. });
        let posted = self.platform.input(&event);
        posted.unwrap_or_else(|error| panic!("{event:?} is posted: {error}"));
        if let Some(paid) = self.owed.iter().rposition(|owed| *owed == event) {
            self.owed.remove(paid);
        }
        Ok(())
    }

    fn to(&mut self, (x, y): (i32, i32)) -> Result<(), Stopped> {
        self.post(InputEvent::PointerMove { x, y })
    }

    fn click(&mut self, on: &RawElement) -> Result<(), Stopped> {
        self.to(middle(on))?;
        self.post(InputEvent::ButtonDown(Button::Left))?;
        self.post(InputEvent::ButtonUp(Button::Left))
    }

    /// Presses and releases `key` with `held` down around it.
    fn tap(&mut self, held: &[Modifier], key: Key) -> Result<(), Stopped> {
        let held = held.iter().map(|modifier| InputKey::Modifier(*modifier));
        let keys: Vec<InputKey> = held.chain([InputKey::Key(key)]).collect();
        for key in &keys {
            self.post(InputEvent::KeyDown(*key))?;
        }
        keys.iter()
            .rev()
            .try_for_each(|key| self.post(InputEvent::KeyUp(*key)))
    }

    fn text(&mut self, text: &str) -> Result<(), Stopped> {
        self.post(InputEvent::Text(text.to_owned()))
    }
}

impl Drop for Hands<'_> {
    fn drop(&mut self) {
        while let Some(release) = self.owed.pop() {
            _ = self.platform.input(&release);
        }
        if self.moved {
            // SAFETY: the call takes two numbers and no pointer.
            _ = unsafe { SetCursorPos(self.home.0, self.home.1) };
        }
    }
}

/// Runs `case` on a Character Map of its own and prints how it went.
fn run(name: &str, case: impl FnOnce(&mut Hands<'_>, &CharacterMap) -> Result<String, Stopped>) {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let front = brought_forward(&mut platform, character_map.window);
    if !in_front(&mut platform, &character_map, name) {
        let now = in_front_now(&mut platform, character_map.window);
        let why = "Character Map did not come to the front, and nothing more was posted";
        return println!("NOT VERIFIED: {name}: {why}, {front}, after it: {now}");
    }
    let bounds = read(&mut platform, &character_map).bounds;
    let home = pointer();
    let mut hands = Hands {
        platform: &mut platform,
        window: character_map.window,
        bounds: bounds.expect("the window has a place on screen"),
        home,
        moved: false,
        owed: Vec::new(),
    };
    let outcome = case(&mut hands, &character_map);
    drop(hands);
    let back = pointer() == home;
    match outcome {
        Ok(seen) => println!("RAN: {name}: {seen}; pointer back where it was: {back}; {front}"),
        Err(why) => println!("NOT VERIFIED: {name}: {why}, {front}"),
    }
}

/// What the field holds, without the line end Character Map keeps in it.
fn typed(hands: &mut Hands<'_>, character_map: &CharacterMap) -> String {
    let root = read(hands.platform, character_map);
    let value = find(&root, Role::TextField, FIELD).value.clone();
    value.unwrap_or_default().trim_end().to_owned()
}

/// Waits until the field holds `text`.
fn holds_text(hands: &mut Hands<'_>, character_map: &CharacterMap, text: &str) {
    let seen = wait_for(|| Some(typed(hands, character_map)).filter(|seen| seen == text));
    let last = typed(hands, character_map);
    assert_eq!(seen.as_deref(), Some(text), "the field holds {last:?}");
}

#[test]
#[ignore = "moves the real pointer over a Character Map it starts"]
fn the_pointer_goes_to_the_pixel_it_is_sent_to() {
    run("pointer moves", |hands, _| {
        // SAFETY: the call takes an index by value and no pointer.
        let metric = |index| unsafe { GetSystemMetrics(index) };
        let desktop = format!(
            "{} display(s), desktop {}x{} from ({}, {})",
            metric(SM_CMONITORS),
            metric(SM_CXVIRTUALSCREEN),
            metric(SM_CYVIRTUALSCREEN),
            metric(SM_XVIRTUALSCREEN),
            metric(SM_YVIRTUALSCREEN)
        );
        // A diagonal of neighbouring pixels: a wrong rounding is off by one
        // every few dozen pixels, along either axis.
        let steps = hands.bounds.width.min(hands.bounds.height).min(240);
        // Moves the pointer had not reached by the first read: core reads once.
        let mut late = 0;
        for step in 0..i32::try_from(steps).expect("at most 240") {
            let aim = (hands.bounds.x + step, hands.bounds.y + step);
            hands.to(aim)?;
            late += u32::from(pointer() != aim);
            let arrived = (0..50).any(|_| {
                pointer() == aim || {
                    sleep(Duration::from_millis(2));
                    false
                }
            });
            // The first miss ends it, so the pointer is held a moment only.
            assert!(arrived, "sent to {aim:?}, arrived at {:?}", pointer());
        }
        // SAFETY: the call takes no argument.
        let dpi = unsafe { GetDpiForSystem() };
        Ok(format!(
            "{steps} of {steps} pixels exact, {late} not at the first read; {desktop}, {}% scale",
            dpi * 100 / 96
        ))
    });
}

/// A measurement that posts nothing: is the middle of each element, as a
/// snapshot places it, inside the rectangle `Platform::windows` gives its
/// window? Drive mode refuses a pointer move to a point outside it.
#[test]
#[ignore = "starts Character Map on the real desktop"]
fn the_middle_of_an_element_lies_in_its_window() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let listed = windows(&mut platform);
    let window = listed.iter().find(|w| w.handle == character_map.window);
    let window = window.expect("Character Map is listed").bounds;
    let root = read(&mut platform, &character_map);
    let placed: Vec<&RawElement> = all(&root)
        .into_iter()
        .filter(|element| element.bounds.is_some())
        .collect();
    let outside: Vec<&&RawElement> = placed
        .iter()
        .filter(|element| !holds(window, middle(element)))
        .collect();
    println!(
        "RAN: coordinate space: window {window:?}; {} of {} elements have their middle \
         outside it",
        outside.len(),
        placed.len()
    );
    for element in outside {
        let (role, name, bounds) = (element.role, &element.name, element.bounds);
        println!("  outside: {role:?} {name:?} at {bounds:?}");
    }
    // The elements the other tests aim at are inside.
    for (role, name) in [
        (Role::CheckBox, "Advanced view"),
        (Role::TextField, FIELD),
        (Role::Group, "Character Grid"),
    ] {
        assert!(holds(window, middle(find(&root, role, name))), "{name}");
    }
}

#[test]
#[ignore = "clicks a check box of a Character Map it starts"]
fn a_click_lands_on_the_element_whose_middle_it_is_sent_to() {
    run("click", |hands, character_map| {
        let root = read(hands.platform, character_map);
        let checked = |root: &RawElement| find(root, Role::CheckBox, "Advanced view").state.checked;
        let before = checked(&root);
        let check_box = find(&root, Role::CheckBox, "Advanced view");
        assert!(holds(hands.bounds, middle(check_box)));
        hands.click(check_box)?;
        let arrived = pointer() == middle(check_box);
        let after = wait_for(|| {
            let now = checked(&read(hands.platform, character_map));
            (now != before).then_some(now)
        });
        assert!(after.is_some(), "the click changes the check box");
        Ok(format!(
            "check box went from {before:?} to {:?}; pointer on its middle: {arrived}",
            after.flatten()
        ))
    });
}

#[test]
#[ignore = "types into the text field of a Character Map it starts"]
fn types_text_and_presses_keys_whatever_the_keyboard_layout() {
    let named = Key::Named;
    run("typing and keys", |hands, character_map| {
        let root = read(hands.platform, character_map);
        let field = find(&root, Role::TextField, FIELD);
        act(
            hands.platform,
            field,
            ElementAction::SetValue("mid".to_owned()),
        )
        .unwrap();

        // The click gives the field the keyboard.
        hands.click(field)?;
        let focused = wait_for(|| {
            let focused = hands.platform.focused(character_map.window);
            focused
                .unwrap()
                .filter(|element| element.role == Role::TextField)
        });
        assert!(focused.is_some(), "the click focuses the field");

        // Latin, an accent, Arabic and a character of two UTF-16 units.
        let text = "Offhand é ش 😀|";
        hands.tap(&[], named(NamedKey::Home))?;
        let started = Instant::now();
        hands.text(text)?;
        let default = started.elapsed().as_millis();
        hands.tap(&[], named(NamedKey::End))?;
        hands.text("z")?;
        holds_text(hands, character_map, &format!("{text}midz"));

        // Shift with a key of the block beside the number pad selects.
        hands.tap(&[Modifier::Shift], named(NamedKey::Home))?;
        // Backspace and not Delete: should the person hold Shift just then,
        // Shift+Delete would cut to the clipboard.
        hands.tap(&[], named(NamedKey::Backspace))?;
        holds_text(hands, character_map, "");

        hands.platform.set_typing_pause(Duration::from_millis(40));
        let started = Instant::now();
        hands.text("abcd")?;
        let slow = started.elapsed();
        assert!(
            slow >= Duration::from_millis(160),
            "four pauses of 40 ms: {slow:?}"
        );
        hands.tap(&[], named(NamedKey::Backspace))?;
        hands.tap(&[], named(NamedKey::Backspace))?;
        hands.tap(&[], named(NamedKey::Left))?;
        hands.text("c")?;
        holds_text(hands, character_map, "acb");

        // A letter key types whatever the layout has on it: one character.
        hands.tap(&[], Key::Char('a'))?;
        let grown = wait_for(|| Some(typed(hands, character_map)).filter(|seen| seen != "acb"));
        let grown = grown.expect("the key a types a character");
        assert_eq!(grown.chars().count(), 4, "{grown:?}");

        Ok(format!(
            "{} characters in {default} ms at the default pause of {} ms; 4 in {} ms at 40 ms",
            text.chars().count(),
            Drive::default().type_pause_millis,
            slow.as_millis()
        ))
    });
}

#[test]
#[ignore = "turns the wheel over the open font list of a Character Map it starts"]
fn the_wheel_scrolls_what_the_pointer_is_over() {
    run("wheel", |hands, character_map| {
        let closed = read(hands.platform, character_map);
        let open = find(&closed, Role::Button, "Open");
        act(hands.platform, open, ElementAction::Press).unwrap();
        // The middle of the open list of fonts and the first font it shows.
        let list = |hands: &mut Hands<'_>| {
            let root = read(hands.platform, character_map);
            let scrolls = |e: &&RawElement| e.role == Role::List && e.capabilities.scroll;
            let list = all(&root).into_iter().find(scrolls)?;
            let shown = |item: &&RawElement| item.role == Role::ListItem && item.bounds.is_some();
            let first = list.children.iter().find(shown)?;
            Some((middle(list), first.name.clone()))
        };
        let (over, top) = wait_for(|| list(hands)).expect("the open list of fonts");
        hands.to(over)?;

        let turn = |direction| InputEvent::Wheel {
            direction,
            amount: 3,
        };
        let first = |hands: &mut Hands<'_>| list(hands).map(|(_, first)| first);
        hands.post(turn(Direction::Down))?;
        let lower = wait_for(|| first(hands).filter(|first| *first != top));
        assert!(lower.is_some(), "three notches down scroll the list down");
        hands.post(turn(Direction::Up))?;
        let back = wait_for(|| first(hands).filter(|first| *first == top));
        assert!(back.is_some(), "three notches up scroll it back");
        Ok("three notches down showed a later font first, three up the first one again".to_owned())
    });
}
