//! How `items` holds `behind::may_act` to what it measures. The rule lets
//! an element that offers Invoke and SelectionItem be pressed behind the
//! window in front only when its `FrameworkId` and control type are a pair
//! of `PRESSED_BEHIND`, which is read here from the crate itself, it is in
//! no drop-down list and its control answers UI Automation itself. So each
//! such item is pressed through `WindowsPlatform::act` too, behind the
//! cover, and `hold` fails when offhand pressed what the calls of the
//! patterns show to move something, or what the rule cannot let through.

use std::thread::sleep;

use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::{PRESSED_BEHIND, WindowsPlatform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID;

use super::{SETTLE, calls};
use crate::apps;

/// What `behind::may_act` says of a press it refuses for this reason.
const REFUSAL: &str = "would bring its window forward";
/// The items the list of `behind.rs` rests on: offhand must press each.
const EVIDENCE: [&str; 4] = [
    "WinForms(.NET) tree-item",
    "WinForms(.NET) list-item",
    "WinForms(.NET) list-view-item",
    "Chromium(Edge) list-item",
];
/// The items whose Invoke was seen to bring their window forward: offhand
/// must refuse each. That of the list view did in one run. In the next its
/// call failed and nothing changed.
const COME_FORWARD: [&str; 2] = [
    "Win32(Character-Map) open-list-item",
    "WinForms(.NET-Framework) list-view-item",
];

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

    /// All of `times` calls were made, and each left the three alone and
    /// took effect: a press that does nothing is not one to let through.
    fn held(self, times: u32) -> bool {
        self.calls == times && self.counts.iter().all(|count| *count == times)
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
    /// What it names and what is above it, to print.
    pub made_by: String,
    /// It is an item of a list that the test opened: a drop-down list.
    pub drop_down: bool,
    /// What the calls of its Invoke did.
    pub invoked: Tally,
    pub pressed: Pressed,
}

impl Cell {
    /// The rule may let it through: it is of a pair of the list and in no
    /// drop-down list. Whether the rule does is for what is above it to say.
    fn may(&self) -> bool {
        let of_a_pair = (PRESSED_BEHIND.iter())
            .any(|(framework, kind)| self.framework == *framework && self.kind == *kind);
        of_a_pair && !self.drop_down
    }

    /// Offhand pressed it.
    fn let_through(&self) -> bool {
        matches!(self.pressed, Ok(Ok(_)))
    }

    /// Offhand refused to press it, as one that would come forward.
    fn refused(&self) -> bool {
        matches!(&self.pressed, Ok(Err(why)) if why.contains(REFUSAL))
    }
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

/// Prints what was seen of each item `behind::may_act` decides for, and
/// fails unless all of this holds.
///
/// - Offhand was asked to press every one of them, behind the cover. An
///   item of a list the test opened that could not be asked for is left
///   out, and says so: the list did not open behind the cover, or offhand
///   does not list the item.
/// - One it pressed is of a pair of the list and in no drop-down list. Its
///   press left the window in front, the keyboard and the pointer alone,
///   and its Invoke left them alone and took effect `times` of `times`.
/// - Every other one it refused as one that would come forward.
/// - It pressed each of `EVIDENCE` and at least one item of each pair of
///   the list.
/// - It refused each of `COME_FORWARD`, and each was there to be asked for.
pub fn hold(cells: &[Cell], times: u32) {
    let mut wrong = Vec::new();
    for (framework, kind) in PRESSED_BEHIND {
        let made =
            |cell: &&Cell| cell.framework == framework && cell.kind == kind && cell.let_through();
        let on: Vec<&str> = cells.iter().filter(made).map(|cell| &*cell.name).collect();
        let pair = format!("FrameworkId {framework:?} with control type {}", kind.0);
        println!("ALLOWED: a press behind the window in front, by {pair}: pressed on {on:?}");
        if on.is_empty() {
            wrong.push(format!(
                "{pair} is on the list, and no such item was pressed"
            ));
        }
    }
    let named = |name: &str| cells.iter().find(|cell| cell.name == name);
    for name in EVIDENCE {
        if !named(name).is_some_and(Cell::let_through) {
            wrong.push(format!(
                "{name} is what the list rests on, and it was not found, or does not offer \
                 Invoke and SelectionItem, or offhand did not press it"
            ));
        }
    }
    for name in COME_FORWARD {
        if !named(name).is_some_and(Cell::refused) {
            wrong.push(format!(
                "the Invoke of {name} was seen to bring its window forward, in one run at \
                 least, and it was not found, or does not offer Invoke and SelectionItem, or \
                 offhand did not refuse it"
            ));
        }
    }
    let (mut asked, mut others, mut refusals, mut left_out) = (0, 0, 0, 0);
    // Those of a pair and in no list that was opened: what is above each
    // decides, and offhand pressed it or refused it by that.
    let (mut pressed, mut by_what_is_above) = (0, Vec::new());
    for cell in cells {
        let may = cell.may();
        let right = match &cell.pressed {
            Ok(Ok(stayed)) => may && *stayed && cell.invoked.held(times),
            Ok(Err(_)) => cell.refused(),
            Err(_) => false,
        };
        let line = format!(
            "{}: made by {}, control type {}, in a list that was opened {} | offhand's press ran \
             and left all alone, or what it said: {:?} | its Invoke: {}",
            cell.name,
            cell.made_by,
            cell.kind.0,
            cell.drop_down,
            cell.pressed,
            cell.invoked.short()
        );
        if cell.drop_down && cell.pressed.is_err() {
            println!("NOT VERIFIED: {line}");
            left_out += 1;
            continue;
        }
        asked += usize::from(cell.pressed.is_ok());
        pressed += u32::from(cell.let_through());
        others += u32::from(!may);
        refusals += u32::from(!may && cell.refused());
        if may && cell.refused() {
            by_what_is_above.push(&*cell.name);
        }
        println!("{}: {line}", if right { "HELD" } else { "NOT HELD" });
        if !right {
            wrong.push(line);
        }
    }
    let all = cells.len() - left_out;
    println!(
        "ASKED: offhand was asked to press {asked} of {all} items that offer Invoke and \
         SelectionItem. It pressed {pressed}. It refused {refusals} of the {others} of them \
         that are of no pair of the list or in a list that was opened, and {} more by what is \
         above them: {by_what_is_above:?}. {left_out} more, of a list that was opened, could \
         not be asked for",
        by_what_is_above.len()
    );
    if asked != all || refusals != others {
        wrong.push("offhand was not asked for every item, or pressed one it may not".to_owned());
    }
    let wrong = wrong.join("\n");
    assert!(
        wrong.is_empty(),
        "`behind::may_act` and what was measured disagree:\n{wrong}"
    );
}
