//! One measurement: call a pattern on an element of a window that is not
//! in front, and see whether the window in front changed and whether the
//! action took effect.

use std::collections::BTreeMap;
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::HWND;

use crate::apps::{self, Started};
use crate::uia::{self, Action, By, Element, Uia};

pub const RUNS: usize = 5;
/// How long after a call the window in front is looked at.
const SETTLE: Duration = Duration::from_millis(300);

/// One action on one kind of element.
pub struct Case {
    pub action: Action,
    /// The elements to call it on. `Select` takes the first that is not
    /// selected, `Focus` takes them in turn, the others take the first.
    pub targets: &'static [By],
    /// The element that shows a button's effect. None: the target itself.
    pub witness: Option<By>,
    /// What to expand when no target is in the tree, such as a combo box
    /// that holds its list only while open.
    pub opener: Option<By>,
}

impl Case {
    pub const fn on(action: Action, targets: &'static [By]) -> Self {
        Self {
            action,
            targets,
            witness: None,
            opener: None,
        }
    }
}

/// What the runs of one case came to. The counts after `valid` are out of
/// the valid runs.
#[derive(Default)]
struct Tally {
    valid: usize,
    front_changed: usize,
    target_in_front: usize,
    took_effect: usize,
    /// How often each thing was seen: who made the element, a failed
    /// call, a run that did not count and why, which window was in front.
    seen: BTreeMap<String, usize>,
}

impl Tally {
    fn saw(&mut self, what: impl Into<String>) {
        *self.seen.entry(what.into()).or_default() += 1;
    }
}

/// Whether what the witness reported before and after a call shows that
/// the action happened. `text` is what `SetValue` set.
pub fn took_effect(action: Action, before: &str, after: &str, text: &str) -> bool {
    match action {
        Action::Nothing => false,
        Action::Invoke | Action::Toggle | Action::Scroll => before != after,
        Action::Select => before == "false" && after == "true",
        // Character Map's field ends its text with a line break.
        Action::SetValue => after.trim_end() == text,
        Action::Focus => after == "true",
    }
}

fn pick(uia: &Uia, window: HWND, case: &Case, run: usize) -> Option<Element> {
    let all = |by: &By| uia.all(window, *by);
    match case.action {
        Action::Select => {
            let unselected = |item: &Element| {
                uia::state(Action::Select, item).is_ok_and(|selected| selected == "false")
            };
            case.targets.iter().flat_map(all).find(unselected)
        }
        Action::Focus => all(&case.targets[run % case.targets.len()])
            .into_iter()
            .next(),
        Action::Nothing | Action::Invoke | Action::Toggle | Action::SetValue | Action::Scroll => {
            all(&case.targets[0]).into_iter().next()
        }
    }
}

/// The window under measurement and the Character Map opened to cover it.
struct Subject<'a> {
    start: &'a dyn Fn() -> Result<Started, &'static str>,
    /// An element the window has once it can be measured.
    ready: By,
    window: Option<Started>,
    cover: Option<Started>,
}

impl Subject<'_> {
    /// The window, not in front. A call may have left it there, and then
    /// it is stopped and started anew: Windows chooses what comes to the
    /// front when it stops, and whether the new one does.
    fn behind(&mut self, uia: &Uia, tally: &mut Tally) -> Result<HWND, &'static str> {
        let behind = |window: &&Started| !apps::in_front(window.window);
        if let Some(window) = self.window.as_ref().filter(behind) {
            return Ok(window.window);
        }
        if let Some(in_front) = self.window.take() {
            drop(in_front);
            tally.saw("the window was started anew");
        }
        let started = (self.start)()?;
        let window = started.window;
        self.window = Some(started);
        apps::wait_for(apps::PATIENCE, || uia.first(window, self.ready))
            .ok_or("not counted: the elements of the new window did not appear")?;
        if apps::behind(window, &mut self.cover) {
            Ok(window)
        } else {
            Err("not counted: the window stayed in front")
        }
    }
}

/// The element of `window` to act on.
fn target(uia: &Uia, window: HWND, case: &Case, run: usize) -> Result<Element, &'static str> {
    if let Some(found) = pick(uia, window, case, run) {
        return Ok(found);
    }
    let opener = case.opener.and_then(|by| uia.first(window, by));
    let opener = opener.ok_or("not counted: the element was not found")?;
    _ = uia::expand(&opener);
    sleep(SETTLE);
    if apps::in_front(window) {
        return Err(
            "not counted: the element is in the tree only while its holder is open, and \
             opening the holder brought the window to the front",
        );
    }
    pick(uia, window, case, run)
        .ok_or("not counted: the element was not found, also once its holder was asked to open")
}

fn run(uia: &Uia, subject: &mut Subject, case: &Case, run: usize) -> Tally {
    let mut tally = Tally::default();
    let found = subject.behind(uia, &mut tally);
    let found = found.and_then(|window| Ok((window, target(uia, window, case, run)?)));
    let (window, target) = match found {
        Ok(found) => found,
        Err(why) => {
            tally.saw(why);
            return tally;
        }
    };
    let witness = match case.witness {
        Some(by) => uia.first(window, by),
        None => Some(target.clone()),
    };
    let Some(witness) = witness else {
        tally.saw("not counted: the element that shows the effect was not found");
        return tally;
    };
    let text = format!("offhand {run}");
    let before = uia::state(case.action, &witness).unwrap_or_default();

    // A window that is still on its way to the front gets there first.
    sleep(SETTLE);
    let front = apps::foreground();
    if apps::in_front(window) {
        tally.saw("not counted: the window came to the front before the call");
        return tally;
    }
    let called = uia::call(case.action, &target, &text);
    sleep(SETTLE);
    let front_after = apps::foreground();

    tally.valid = 1;
    tally.front_changed = usize::from(front_after != front);
    tally.target_in_front = usize::from(apps::in_front(window));
    let after = uia::state(case.action, &witness).unwrap_or_default();
    tally.took_effect = usize::from(took_effect(case.action, &before, &after, &text));
    tally.saw(uia::made_by(&target));
    if let Err(error) = called {
        // Success with nothing returned: the element has no such pattern.
        tally.saw(format!("call failed {:#010X}", error.code().0));
    }
    let in_front_before = if front.is_invalid() {
        "in front before: no window"
    } else if subject
        .cover
        .as_ref()
        .is_some_and(|cover| cover.window == front)
    {
        "in front before: our other window"
    } else {
        "in front before: a window that is not ours"
    };
    tally.saw(in_front_before);
    tally
}

/// Runs every case `RUNS` times on a window that `start` opens, and prints
/// one line for each.
pub fn measure(
    uia: &Uia,
    framework: &str,
    start: &dyn Fn() -> Result<Started, &'static str>,
    ready: By,
    cases: &[Case],
) {
    let mut subject = Subject {
        start,
        ready,
        window: None,
        cover: None,
    };
    for case in cases {
        let mut total = Tally::default();
        for number in 0..RUNS {
            let one = run(uia, &mut subject, case, number);
            total.valid += one.valid;
            total.front_changed += one.front_changed;
            total.target_in_front += one.target_in_front;
            total.took_effect += one.took_effect;
            for (what, times) in one.seen {
                *total.seen.entry(what).or_default() += times;
            }
        }
        let Tally {
            valid,
            front_changed,
            target_in_front,
            took_effect,
            seen,
        } = total;
        let seen: Vec<String> = seen
            .iter()
            .map(|(what, times)| format!("{what} x{times}"))
            .collect();
        let auto_set_focus = if uia.auto_set_focus() { "on" } else { "off" };
        println!(
            "{framework} | AutoSetFocus {auto_set_focus} | {:?} | runs {RUNS} | valid {valid} | \
             window in front changed {front_changed}/{valid} | target came to the front \
             {target_in_front}/{valid} | took effect {took_effect}/{valid} | {}",
            case.action,
            seen.join("; ")
        );
    }
}
