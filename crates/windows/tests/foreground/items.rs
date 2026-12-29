//! What selecting and pressing a tab, a tree item and a list item does
//! while their window is behind the one in front, for each UI framework
//! that can be started here (issue 214), and a check that `act.rs` lets
//! such a press through only where these lines show it leaves the window
//! in front, the keyboard and the pointer alone.
//!
//! `cargo test -p offhand-windows --test foreground items:: -- --ignored --nocapture`
//!
//! `act.rs` refuses a press behind the window in front for an element that
//! offers both Invoke and SelectionItem, because one such press, on an item
//! of an open Win32 list, brought its window forward. It lets through those
//! `mapping::PRESSED_BEHIND` names. This calls the patterns themselves, with
//! no rule of `WindowsPlatform::act` in between: Select, Invoke, Expand or
//! Collapse, and the default action of LegacyIAccessible, on each control,
//! with UI Automation's `AutoSetFocus` setting off, as `TreeReader` makes
//! it. Invoke is called `REPEATS` times, until one brings a window forward,
//! and the others once. An item that offers Invoke and SelectionItem is
//! first pressed through `WindowsPlatform::act` too, which says what the
//! rule makes of it. The item of Character Map's open list of fonts is one
//! of them: the one press that was seen to bring a window forward.
//!
//! A Character Map covers the window (`Run::covered`). A call is made only
//! while that one is the window in front: otherwise the line says
//! `NOT VERIFIED` and nothing is called. One line is printed for each
//! framework, control and pattern, and all of them once more at the end.
//! Then `held::hold` fails the test where the rule and the lines disagree.
//!
//! This posts no input and moves no pointer. An app may, in answer to a
//! call: `act.rs` says the Invoke of a Win32 list item is a double click
//! with the real mouse, and "pointer stayed" is there to show that.

mod calls;
mod controls;
mod held;

use std::thread::sleep;
use std::time::{Duration, Instant};

use calls::{PATTERNS, Pattern};
use controls::{Control, LIST, OPEN_LIST, TAB, TREE, VIEW, target};
use held::{Cell, Pressed, Tally};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID;

use crate::apps::{self, Started};
use crate::uia::By::{self, Id};
use crate::uia::{self, Uia};

/// How long after a call the desktop is looked at again.
const SETTLE: Duration = Duration::from_millis(300);
/// How long a new Character Map may take to be the window in front.
const COMES: Duration = Duration::from_secs(3);
/// How often the Invoke of an item is called.
const REPEATS: u32 = 10;
/// The framework whose item offhand must still refuse to press.
const COMES_FORWARD: &str = "Win32(Character-Map)";

const POWERSHELL: &str = "powershell";
/// PowerShell 7, whose Windows Forms and WPF are those of .NET.
const PWSH: &str = "pwsh";

struct Run {
    uia: Uia,
    /// What presses an item as offhand does.
    platform: WindowsPlatform,
    /// The Character Map that covers the window under measurement.
    cover: Option<Started>,
    /// Every line in short, for the table at the end.
    table: Vec<String>,
    /// The items `act.rs` decides for, for `held::hold`.
    cells: Vec<Cell>,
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

    /// One call on one item of `window`. Ok: whether the window in front,
    /// the keyboard and the pointer stayed and the call took effect, or
    /// None for a pattern the item does not offer, and what else to print.
    /// Err: why nothing was called.
    fn one(
        &mut self,
        window: HWND,
        witness: Option<By>,
        control: &Control,
        pattern: Pattern,
    ) -> Result<(Option<[bool; 4]>, String), String> {
        let cover = self.covered(window)?;
        let item = target(&self.uia, window, control)?;
        let offered = PATTERNS.iter().filter(|pattern| pattern.offered_by(&item));
        let offered: Vec<String> = offered.map(|pattern| format!("{pattern:?}")).collect();
        let offered = offered.join(" ");
        let about = format!("made by {} | offers {offered}", uia::made_by(&item));
        if !pattern.offered_by(&item) {
            return Ok((None, about));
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
        let held = [front == cover, keys_now == keys, at_now == at, is != was];
        let rest = format!(
            "call {called} after {took} ms | before: {was} | after: {is} | in front after: {} | \
             active after: {} | the element's window or one it owns is in front after: {} | \
             pointer {at:?} -> {at_now:?} | default action {default:?} | the element that says \
             what the window saw was looked for and not found: {untold} | {about}",
            whose(front),
            whose(keys_now.0),
            apps::in_front(window)
        );
        Ok((Some(held), rest))
    }

    /// Offhand's own press of the item of `control`, behind the cover, with
    /// what `act.rs` tells such an item by. None for an item that does not
    /// offer both Invoke and SelectionItem, or was not found.
    fn pressed(
        &mut self,
        window: HWND,
        control: &Control,
    ) -> Option<(String, UIA_CONTROLTYPE_ID, Pressed)> {
        let cover = self.covered(window);
        let item = target(&self.uia, window, control).ok()?;
        if !(Pattern::Invoke.offered_by(&item) && Pattern::Select.offered_by(&item)) {
            return None;
        }
        let (framework, kind) = uia::pair(&item);
        let name = uia::name(&item);
        let pressed = cover.and_then(|cover| held::press(&mut self.platform, window, &name, cover));
        Some((framework, kind, pressed))
    }

    /// One pattern on one control: a line for it here and in the table.
    fn cell(
        &mut self,
        framework: &str,
        window: HWND,
        witness: Option<By>,
        control: &Control,
        pattern: Pattern,
    ) {
        let name = format!("{framework} {} {pattern:?}", control.name);
        let invoke = matches!(pattern, Pattern::Invoke);
        let pressed = if invoke {
            self.pressed(window, control)
        } else {
            None
        };
        if let Some((_, _, pressed)) = &pressed {
            let said = if pressed.is_err() {
                "NOT VERIFIED"
            } else {
                "PRESSED"
            };
            println!("{said}: {name}: offhand's own press, behind the cover: {pressed:?}");
        }
        let (mut tally, mut first, mut stopped) = (Tally::default(), None, None);
        for call in 1..=if invoke { REPEATS } else { 1 } {
            match self.one(window, witness, control, pattern) {
                Ok((Some(held), rest)) => {
                    tally.add(held);
                    if call > 1 && held[..3].contains(&false) {
                        println!("MOVED: {name}: call {call}: {rest}");
                    }
                    first.get_or_insert(rest);
                    // What came forward is not covered again (Character Map).
                    if !held[0] {
                        break;
                    }
                }
                Ok((None, about)) => {
                    println!("RAN: {name}: not offered by the element | {about}");
                    stopped = Some("not offered by the element");
                    break;
                }
                Err(why) => {
                    println!("NOT VERIFIED: {name}: call {call}: {why}");
                    stopped = Some("NOT VERIFIED");
                    break;
                }
            }
        }
        let short = match (first, stopped) {
            (Some(rest), stopped) => {
                let short = tally.short() + stopped.map_or("", |_| ", then NOT VERIFIED");
                println!("RAN: {name}: {short} | the first call: {rest}");
                short
            }
            (None, stopped) => stopped.unwrap_or_default().to_owned(),
        };
        let (control, pattern) = (control.name, format!("{pattern:?}"));
        let line = format!("{framework:<26}{control:<16}{pattern:<21}{short}");
        self.table.push(line);
        if let Some((made_by, kind, pressed)) = pressed {
            self.cells.push(Cell {
                name: format!("{framework} {control}"),
                framework: made_by,
                kind,
                invoked: tally,
                pressed,
            });
        }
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
                self.cell(framework, subject.window, witness, control, pattern);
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
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut run = Run {
        uia: Uia::new(false),
        platform: platform.expect("UI Automation starts on a desktop"),
        cover: None,
        table: Vec::new(),
        cells: Vec::new(),
    };
    let forms = include_str!("items_forms.ps1");
    let wpf = include_str!("items_wpf.ps1");
    let seen = Some(Id("lbl"));
    let (own, of_forms) = ([&TAB, &TREE, &LIST], [&TAB, &TREE, &LIST, &VIEW]);
    let scripted: [(_, _, _, _, &[&Control]); 5] = [
        (
            "WinForms(.NET-Framework)",
            POWERSHELL,
            forms,
            seen,
            &of_forms,
        ),
        ("WPF(.NET-Framework)", POWERSHELL, wpf, seen, &own),
        // This window does not say what it saw: Windows draws its controls.
        (
            "Win32",
            POWERSHELL,
            include_str!("items_win32.ps1"),
            None,
            &own,
        ),
        ("WinForms(.NET)", PWSH, forms, seen, &of_forms),
        ("WPF(.NET)", PWSH, wpf, seen, &own),
    ];
    for (framework, shell, script, witness, controls) in scripted {
        let waits = if shell == PWSH { 4 } else { 1 };
        let started = apps::scripted_by(shell, script, waits);
        run.measure(framework, started, witness, controls);
    }
    let character_map = Ok(apps::character_map());
    run.measure(COMES_FORWARD, character_map, None, &[&OPEN_LIST]);
    let edge = apps::edge(include_str!("items.html")).map_err(str::to_owned);
    run.measure("Chromium(Edge)", edge, seen, &own);
    drop(run.cover.take());

    println!(
        "SUMMARY: {} lines. Each call was made with AutoSetFocus off, on an item behind a \
         Character Map that was in front: Invoke up to {REPEATS} times, the others once.",
        run.table.len()
    );
    let (framework, control, pattern) = ("framework", "control", "pattern");
    println!("{framework:<26}{control:<16}{pattern:<21}result");
    for line in &run.table {
        println!("{line}");
    }
    held::hold(&run.cells, REPEATS, COMES_FORWARD);
}
