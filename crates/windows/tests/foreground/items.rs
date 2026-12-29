//! A measurement for issue 214, not a check: what selecting and pressing a
//! tab, a tree item and a list item does while their window is behind the
//! one in front, for each UI framework that can be started here.
//!
//! `cargo test -p offhand-windows --test foreground items:: -- --ignored --nocapture`
//!
//! `act.rs` refuses a press behind the window in front for every element
//! that offers both Invoke and SelectionItem, because one such press, on an
//! item of an open Win32 list, brought its window forward. This calls the
//! patterns themselves, with no rule of `WindowsPlatform::act` in between,
//! so that what is refused today is what is measured: Select, Invoke,
//! Expand or Collapse, and the default action of LegacyIAccessible, each
//! once on each control, with UI Automation's `AutoSetFocus` setting off, as
//! `TreeReader` makes it. The item of Character Map's open list of fonts is
//! measured too: the one press that was seen to bring a window forward.
//!
//! A Character Map covers the window (`Run::covered`). A call is made only
//! while that one is the window in front: otherwise the line says
//! `NOT VERIFIED` and nothing is called. One line is printed for each
//! framework, control and pattern, and all of them once more at the end.
//! Nothing is held to what a line says: the lines are the result.
//!
//! This posts no input and moves no pointer. An app may, in answer to a
//! call: `act.rs` says the Invoke of a Win32 list item is a double click
//! with the real mouse, and "pointer stayed" is there to show that.

mod calls;

use std::thread::sleep;
use std::time::{Duration, Instant};

use calls::{PATTERNS, Pattern};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ComboBoxControlTypeId, UIA_ListItemControlTypeId, UIA_TabItemControlTypeId,
    UIA_TreeItemControlTypeId,
};

use crate::apps::{self, Started};
use crate::uia::By::{self, Id, Kind, Named};
use crate::uia::{self, Action, Element, Uia};

/// How long after a call the desktop is looked at again.
const SETTLE: Duration = Duration::from_millis(300);
/// How long a new Character Map may take to be the window in front.
const COMES: Duration = Duration::from_secs(3);

const POWERSHELL: &str = "powershell";
/// PowerShell 7, whose Windows Forms and WPF are those of .NET.
const PWSH: &str = "pwsh";

/// One kind of item. A call goes to the first of `items` that is not
/// selected, so that choosing it shows, or to the first when none says so.
struct Control {
    name: &'static str,
    items: &'static [By],
    /// What to expand when no item is in the tree.
    opener: Option<By>,
}

/// The items every window of `items_*.ps1` and `items.html` has.
const TAB: Control = Control {
    name: "tab",
    items: &[
        Named(UIA_TabItemControlTypeId, "North"),
        Named(UIA_TabItemControlTypeId, "South"),
    ],
    opener: None,
};
const TREE: Control = Control {
    name: "tree-item",
    items: &[
        Named(UIA_TreeItemControlTypeId, "Fruit"),
        Named(UIA_TreeItemControlTypeId, "Grain"),
    ],
    opener: None,
};
const LIST: Control = Control {
    name: "list-item",
    items: &[
        Named(UIA_ListItemControlTypeId, "Red"),
        Named(UIA_ListItemControlTypeId, "Green"),
    ],
    opener: None,
};
/// The fonts of Character Map, which are in the tree while their list is open.
const OPEN_LIST: Control = Control {
    name: "open-list-item",
    items: &[Kind(UIA_ListItemControlTypeId)],
    opener: Some(Named(UIA_ComboBoxControlTypeId, "Font :")),
};

/// The item of `control` to call, with its list opened when it has to be.
fn target(uia: &Uia, window: HWND, control: &Control) -> Result<Element, String> {
    let pick = || {
        let found = |by: &By| uia.all(window, *by);
        let all: Vec<Element> = control.items.iter().flat_map(found).collect();
        let unselected = |item: &&Element| {
            uia::state(Action::Select, item).is_ok_and(|selected| selected == "false")
        };
        all.iter().find(unselected).or(all.first()).cloned()
    };
    if let Some(found) = pick() {
        return Ok(found);
    }
    // What the window has of the item's kind, to tell a wrong name from no item.
    let missing = |opened: &str| {
        let kind = control.items.iter().find_map(|by| match by {
            Named(kind, _) | Kind(kind) => Some(Kind(*kind)),
            Id(_) => None,
        });
        let kin = kind.map_or_else(Vec::new, |kind| uia.all(window, kind));
        let named = |one: &Element| uia::state(Action::Nothing, one).unwrap_or_default();
        let kin: Vec<String> = kin.iter().take(8).map(named).collect();
        format!("the element was not found{opened}; of its kind the window has {kin:?}")
    };
    let opener = control.opener.and_then(|by| uia.first(window, by));
    let opener = opener.ok_or_else(|| missing(""))?;
    let opened = uia::expand(&opener);
    sleep(SETTLE);
    pick().ok_or_else(|| {
        missing(&format!(
            ", also once its holder was asked to open: {opened:?}"
        ))
    })
}

struct Run {
    uia: Uia,
    /// The Character Map that covers the window under measurement.
    cover: Option<Started>,
    /// Every line in short, for the table at the end.
    table: Vec<String>,
}

impl Run {
    /// The cover, in front. One that is not in front is replaced the way
    /// `apps::behind` covers a window: one more Character Map is opened, and
    /// whether it comes to the front is left to Windows.
    fn covered(&mut self, window: HWND) -> Result<HWND, String> {
        let front = apps::foreground();
        let in_front = |cover: &&Started| cover.window == front;
        if let Some(cover) = self.cover.as_ref().filter(in_front) {
            return Ok(cover.window);
        }
        let newer = apps::character_map();
        let cover = newer.window;
        let came = apps::wait_for(COMES, || (apps::foreground() == cover).then_some(()));
        // The older one is not in front, so closing it moves nothing.
        self.cover = Some(newer);
        if came.is_none() {
            let front = if apps::in_front(window) {
                "the window to act on"
            } else if apps::foreground().is_invalid() {
                "no window"
            } else {
                "a window that is not ours"
            };
            return Err(format!(
                "a new Character Map was not in front within {COMES:?}: in front is {front}"
            ));
        }
        // The keyboard focus inside it follows the window to the front.
        sleep(SETTLE);
        Ok(cover)
    }

    /// One call on one item of `window`. Ok: what to print of it in short,
    /// and the rest. Err: why nothing was called.
    fn one(
        &mut self,
        window: HWND,
        witness: Option<By>,
        control: &Control,
        pattern: Pattern,
    ) -> Result<(String, String), String> {
        let cover = self.covered(window)?;
        let item = target(&self.uia, window, control)?;
        let offered = PATTERNS.iter().filter(|pattern| pattern.offered_by(&item));
        let offered: Vec<String> = offered.map(|pattern| format!("{pattern:?}")).collect();
        // `act::may_act` refuses a press of an element that offers these two.
        let refused = Pattern::Invoke.offered_by(&item) && Pattern::Select.offered_by(&item);
        let about = format!(
            "made by {} | offers {} | a press of it behind is refused today: {refused}",
            uia::made_by(&item),
            offered.join(" ")
        );
        if !pattern.offered_by(&item) {
            return Ok(("not offered by the element".to_owned(), about));
        }
        if apps::foreground() != cover {
            return Err(format!(
                "the cover was not in front any more once the element was found, opened its \
                 holder or not | {about}"
            ));
        }
        let told = witness.and_then(|by| self.uia.first(window, by));
        let untold = witness.is_some() && told.is_none();
        let default = calls::default_action(&item);
        let (keys, at) = (calls::keyboard(), calls::pointer());
        let was = calls::state(&item, told.as_ref());

        let began = Instant::now();
        let called = calls::call(pattern, &item);
        let took = began.elapsed().as_millis();
        sleep(SETTLE);

        let (front, keys_now, at_now) = (apps::foreground(), calls::keyboard(), calls::pointer());
        let is = calls::state(&item, told.as_ref());
        let whose = |window_now: HWND| {
            if window_now == cover {
                "the cover"
            } else if window_now.is_invalid() {
                "no window"
            } else if window_now == window {
                "the element's window"
            } else {
                "another window"
            }
        };
        let called = match called {
            Ok(()) => "ok".to_owned(),
            Err(error) => format!("failed {:#010X} {:?}", error.code().0, error.message()),
        };
        let short = format!(
            "front stayed {}, keyboard stayed {}, pointer stayed {}, took effect {}",
            front == cover,
            keys_now == keys,
            at_now == at,
            is != was
        );
        let rest = format!(
            "call {called} after {took} ms | before: {was} | after: {is} | in front after: {} | \
             active after: {} | the element's window or one it owns is in front after: {} | \
             pointer {at:?} -> {at_now:?} | default action {default:?} | the element that says \
             what the window saw was looked for and not found: {untold} | {about}",
            whose(front),
            whose(keys_now.0),
            apps::in_front(window)
        );
        Ok((short, rest))
    }

    /// Every pattern on every one of `controls` in the window that
    /// `started` holds, which is stopped when this returns.
    fn measure(
        &mut self,
        framework: &str,
        started: Result<Started, String>,
        witness: Option<By>,
        controls: &[&Control],
    ) {
        let began = Instant::now();
        // Any of the items, or what opens them: one that is missing has a
        // line of its own to say so.
        let any = |window: HWND| {
            let wanted = |control: &&Control| {
                control
                    .opener
                    .into_iter()
                    .chain(control.items.iter().copied())
            };
            let mut wanted = controls.iter().flat_map(wanted);
            wanted.find_map(|by| self.uia.first(window, by))
        };
        let ready = started.and_then(|subject| {
            let there = apps::wait_for(apps::PATIENCE, || any(subject.window));
            let none = format!("its window showed no item within {:?}", apps::PATIENCE);
            there.map(|_| subject).ok_or(none)
        });
        let subject = match ready {
            Ok(subject) => subject,
            Err(why) => {
                println!("NOT VERIFIED: {why}: {framework} was not measured");
                self.table
                    .push(format!("{framework:<26}NOT VERIFIED: {why}"));
                return;
            }
        };
        let shown = began.elapsed().as_millis();
        for control in controls {
            for pattern in PATTERNS {
                let name = format!("{framework} {} {pattern:?}", control.name);
                let short = match self.one(subject.window, witness, control, pattern) {
                    Ok((short, rest)) => {
                        println!("RAN: {name}: {short} | {rest}");
                        short
                    }
                    Err(why) => {
                        println!("NOT VERIFIED: {name}: {why}");
                        "NOT VERIFIED".to_owned()
                    }
                };
                let (control, pattern) = (control.name, format!("{pattern:?}"));
                let line = format!("{framework:<26}{control:<16}{pattern:<21}{short}");
                self.table.push(line);
            }
        }
        println!(
            "{framework}: its window was ready after {shown} ms, and all of it took {} ms",
            began.elapsed().as_millis()
        );
    }
}

#[test]
#[ignore = "starts windows of Windows Forms, WPF and Win32 controls, Edge and Character Maps on the real desktop"]
fn selects_and_presses_items_behind_the_window_in_front() {
    let _alone = crate::alone();
    let mut run = Run {
        uia: Uia::new(false),
        cover: None,
        table: Vec::new(),
    };
    let forms = include_str!("items_forms.ps1");
    let wpf = include_str!("items_wpf.ps1");
    let (seen, own) = (Some(Id("lbl")), [&TAB, &TREE, &LIST]);
    let scripted = [
        ("WinForms(.NET-Framework)", POWERSHELL, forms, seen),
        ("WPF(.NET-Framework)", POWERSHELL, wpf, seen),
        // This window does not say what it saw: Windows draws its controls.
        ("Win32", POWERSHELL, include_str!("items_win32.ps1"), None),
        ("WinForms(.NET)", PWSH, forms, seen),
        ("WPF(.NET)", PWSH, wpf, seen),
    ];
    for (framework, shell, script, witness) in scripted {
        let waits = if shell == PWSH { 4 } else { 1 };
        let started = apps::scripted_by(shell, script, waits);
        run.measure(framework, started, witness, &own);
    }
    let character_map = Ok(apps::character_map());
    run.measure("Win32(Character-Map)", character_map, None, &[&OPEN_LIST]);
    let edge = apps::edge(include_str!("items.html")).map_err(str::to_owned);
    run.measure("Chromium(Edge)", edge, seen, &own);
    drop(run.cover.take());

    println!(
        "SUMMARY: {} lines. Each call was made once, with AutoSetFocus off, on an item behind a \
         Character Map that was in front.",
        run.table.len()
    );
    let (framework, control, pattern) = ("framework", "control", "pattern");
    println!("{framework:<26}{control:<16}{pattern:<21}result");
    for line in &run.table {
        println!("{line}");
    }
}
