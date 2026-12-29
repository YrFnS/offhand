//! How `items` holds `act::may_act` to what it measures. The rule lets an
//! element that offers Invoke and SelectionItem be pressed behind the
//! window in front only when its `FrameworkId` and control type are a pair
//! of `PRESSED_BEHIND`, which is read here from the crate itself. So each
//! such item is pressed through `WindowsPlatform::act` too, behind the
//! cover, and `hold` fails when what offhand did and what the calls of the
//! patterns showed are not what the list says.

use std::thread::sleep;

use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::{PRESSED_BEHIND, WindowsPlatform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID;

use super::{SETTLE, calls};
use crate::apps;

/// What `act::may_act` says of a press it refuses for this reason.
const REFUSAL: &str = "would bring its window forward";

/// How many calls were made, and after how many of them the window in
/// front, the keyboard and the pointer were as before, and the item or its
/// window was not: the call took effect.
#[derive(Clone, Copy, Default)]
pub struct Tally {
    pub calls: u32,
    counts: [u32; 4],
}

impl Tally {
    pub fn add(&mut self, held: [bool; 4]) {
        self.calls += 1;
        for (count, held) in self.counts.iter_mut().zip(held) {
            *count += u32::from(held);
        }
    }

    pub fn short(self) -> String {
        let ([front, keyboard, pointer, effect], of) = (self.counts, self.calls);
        format!(
            "front stayed {front} of {of}, keyboard stayed {keyboard} of {of}, pointer stayed \
             {pointer} of {of}, took effect {effect} of {of}"
        )
    }

    /// All of `times` calls were made, and each left the three alone.
    fn left_alone(self, times: u32) -> bool {
        self.calls == times && self.counts[..3].iter().all(|count| *count == times)
    }
}

/// What offhand's own press did: Ok when it ran, and then whether the
/// window in front, the keyboard and the pointer stayed; Err with what
/// offhand said when it refused. The outer Err is why offhand was not asked.
pub type Pressed = Result<Result<bool, String>, String>;

/// An item that offers Invoke and SelectionItem.
pub struct Cell {
    /// The framework and the control, as the lines name them.
    pub name: String,
    pub framework: String,
    pub kind: UIA_CONTROLTYPE_ID,
    /// What the calls of its Invoke did.
    pub invoked: Tally,
    pub pressed: Pressed,
}

fn listed<'a>(root: &'a RawElement, name: &str) -> Option<&'a RawElement> {
    let can = root.capabilities;
    if root.name == name && can.press && can.select {
        return Some(root);
    }
    root.children.iter().find_map(|child| listed(child, name))
}

/// Presses the item called `name` in `window` as offhand does, while
/// `cover` is the window in front.
pub fn press(platform: &mut WindowsPlatform, window: HWND, name: &str, cover: HWND) -> Pressed {
    let unread = |error| format!("offhand could not read the item's window: {error}");
    platform.windows().map_err(unread)?;
    let root = platform.snapshot(WindowHandle(window.0 as usize as u64));
    let root = root.map_err(unread)?;
    let item = listed(&root, name);
    let item = item.ok_or(format!("offhand lists no {name:?} to press and select"))?;
    if apps::foreground() != cover {
        return Err("the cover was not in front any more once offhand had read the window".into());
    }
    let before = (calls::keyboard(), calls::pointer());
    let done = platform.act(item.handle, &ElementAction::Press);
    sleep(SETTLE);
    let stayed = apps::foreground() == cover && (calls::keyboard(), calls::pointer()) == before;
    Ok(done.map(|()| stayed).map_err(|error| error.message))
}

/// Prints what the rule allows and what was seen of each item it decides
/// for, and fails unless: every allowed pair was measured; the Invoke of
/// each item of an allowed pair left the window in front, the keyboard and
/// the pointer alone `times` of `times`, and offhand pressed it and left
/// them alone too; offhand refused every other item it was asked to press;
/// and it was asked for, and refused, the item of the framework `refused`.
pub fn hold(cells: &[Cell], times: u32, refused: &str) {
    let mut wrong = Vec::new();
    for (framework, kind) in PRESSED_BEHIND {
        let made = |cell: &&Cell| cell.framework == framework && cell.kind == kind;
        let on: Vec<&str> = cells.iter().filter(made).map(|cell| &*cell.name).collect();
        let pair = format!("FrameworkId {framework:?} with control type {}", kind.0);
        println!("ALLOWED: a press behind the window in front, by {pair}: measured on {on:?}");
        if on.is_empty() {
            wrong.push(format!("{pair} is allowed, and no such item was measured"));
        }
    }
    for cell in cells {
        let allowed = (PRESSED_BEHIND.iter())
            .any(|(framework, kind)| cell.framework == *framework && cell.kind == *kind);
        let right = match (&cell.pressed, allowed) {
            (Ok(Ok(stayed)), true) => *stayed && cell.invoked.left_alone(times),
            (Ok(Err(why)), false) => why.contains(REFUSAL),
            // Not asked, so nothing is known of what the rule does there.
            (Err(_), false) => !cell.name.starts_with(refused),
            (Ok(Ok(_)), false) | (Ok(Err(_)) | Err(_), true) => false,
        };
        let line = format!(
            "{}: FrameworkId {:?}, control type {}, allowed {allowed} | offhand's press ran and \
             left all alone, or what it said: {:?} | its Invoke: {}",
            cell.name,
            cell.framework,
            cell.kind.0,
            cell.pressed,
            cell.invoked.short()
        );
        println!("{}: {line}", if right { "HELD" } else { "NOT HELD" });
        if !right {
            wrong.push(line);
        }
    }
    if !cells.iter().any(|cell| cell.name.starts_with(refused)) {
        wrong.push(format!("no item of {refused} was pressed through offhand"));
    }
    let wrong = wrong.join("\n");
    assert!(
        wrong.is_empty(),
        "`act::may_act` and what was measured disagree:\n{wrong}"
    );
}
