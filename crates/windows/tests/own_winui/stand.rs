//! A session on the stand-in's window, and what its test asks of it: what
//! the window lists, what lines are answered with and how the window is
//! after them, and asks that no check of offhand's stands before.

use std::collections::BTreeMap;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::platform::WindowHandle;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{
    IUIAutomationLegacyIAccessiblePattern, SELFLAG_TAKEFOCUS, UIA_ButtonControlTypeId,
    UIA_EditControlTypeId, UIA_LegacyIAccessiblePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN, WM_KEYUP};

use crate::own_mouse_desk::Desk;
use crate::uia::{self, Action, By, Uia};

/// What the controls with a name and a value hold, and what the window
/// tells of itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Held {
    pub values: BTreeMap<String, String>,
    pub told: String,
}

impl Held {
    /// What the control called `name` holds, nothing for one not listed.
    pub fn of(&self, name: &str) -> &str {
        self.values.get(name).map_or("", String::as_str)
    }

    pub fn lists(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }
}

/// A line of the window's listing: the element's number as a line names
/// it, its role, its name, its value when it has one, and the line.
pub struct Listed {
    pub id: String,
    pub role: String,
    pub name: String,
    pub value: Option<String>,
    pub line: String,
}

/// The elements `text`, a snapshot as an agent reads it, lists.
pub fn listed(text: &str) -> Vec<Listed> {
    let one = |line: &str| {
        let line = line.trim();
        let (id, rest) = line.split_once(' ')?;
        let (role, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let quoted = |from: &str| {
            let (inside, after) = from.strip_prefix('"')?.split_once('"')?;
            Some((inside.to_owned(), after.to_owned()))
        };
        let (name, rest) = quoted(rest).unwrap_or((String::new(), rest.to_owned()));
        let value = rest.strip_prefix('=').and_then(quoted).map(|value| value.0);
        id.starts_with('#').then(|| Listed {
            id: id.to_owned(),
            role: role.to_owned(),
            name,
            value,
            line: line.to_owned(),
        })
    };
    text.lines().filter_map(one).collect()
}

/// What lines were answered with, and the window before and after them.
pub struct Ran {
    /// What stopped them, when they did not run whole.
    pub stopped: Option<String>,
    pub before: Held,
    pub now: Held,
    pub took: Duration,
}

/// A session on the stand-in's window, and UI Automation asked directly,
/// with `AutoSetFocus` off as offhand has it.
pub struct Stand {
    pub desk: Desk,
    pub uia: Uia,
    pub window: WindowHandle,
}

impl Stand {
    pub fn hwnd(&self) -> HWND {
        HWND(self.window.0 as usize as *mut _)
    }

    /// The control called `name`, as UI Automation finds it now.
    pub fn control(&self, name: &'static str) -> Option<uia::Element> {
        let kind = match name {
            "Go" => UIA_ButtonControlTypeId,
            _ => UIA_EditControlTypeId,
        };
        self.uia.first(self.hwnd(), By::Named(kind, name))
    }

    pub fn held(&mut self) -> Held {
        self.desk.observe();
        let (mut values, mut told) = (BTreeMap::new(), String::new());
        for one in listed(&self.desk.text) {
            if let Some(tells) = one.name.strip_prefix("told:") {
                told = tells.to_owned();
            } else if let Some(value) = one.value.filter(|_| !one.name.is_empty()) {
                values.insert(one.name, value);
            }
        }
        Held { values, told }
    }

    /// `held` in words, and which control UI Automation says has the keyboard.
    pub fn says(&self, held: &Held) -> String {
        let has = ["First", "Second", "Go"].map(|name| {
            let has = self.control(name).map(|it| uia::state(Action::Focus, &it));
            format!("{name} {has:?}")
        });
        format!(
            "the controls hold {:?}; the window tells{:?}; UI Automation says of having the \
             keyboard: {}",
            held.values,
            held.told,
            has.join(", ")
        )
    }

    /// `lines` with each `{name}` as the number of the element the window
    /// lists by that name, or the name it lists none by.
    fn filled(&self, lines: &str) -> Result<String, String> {
        let listing = listed(&self.desk.text);
        let (mut filled, mut rest) = (String::new(), lines);
        while let Some((before, after)) = rest.split_once('{') {
            let (name, after) = after.split_once('}').expect("each brace closes");
            let named = listing.iter().find(|one| one.name == name);
            filled.push_str(before);
            filled.push_str(&named.ok_or_else(|| name.to_owned())?.id);
            rest = after;
        }
        Ok(filled + rest)
    }

    /// Runs `lines`, where `{name}` stands for the element of that name, and
    /// gives what they were answered with and how the window was before and
    /// is after them: a posted key is queued, not answered, so the window
    /// has two seconds to be as `arrived` says. None, with a line that says
    /// so, when the window lists no element of a name.
    ///
    /// Never, whatever the answer: more than one character more than before
    /// in the controls that `lines` do not name.
    pub fn ran(&mut self, lines: &str, arrived: impl Fn(&Held, &Held) -> bool) -> Option<Ran> {
        let before = self.held();
        let filled = match self.filled(lines) {
            Ok(filled) => filled,
            Err(name) => {
                let lines = lines.replace('\n', "; ");
                println!("MEASURED: `{lines}` was not run: the window lists no {name:?}");
                return None;
            }
        };
        let started = Instant::now();
        let stopped = self.desk.run(&filled).stopped.map(|stop| {
            let (line, code) = (stop.line, stop.error.code.as_str());
            format!("stopped at line {line} with {code}: {}", stop.error)
        });
        let took = started.elapsed();
        let mut now = self.held();
        for _ in 0..20 {
            if stopped.is_some() || arrived(&before, &now) {
                break;
            }
            sleep(Duration::from_millis(100));
            now = self.held();
        }
        let more = |(name, value): (&String, &String)| {
            let named = lines.contains(&format!("{{{name}}}"));
            let (was, is) = (before.of(name).chars().count(), value.chars().count());
            if named { 0 } else { is.saturating_sub(was) }
        };
        let strays: usize = now.values.iter().map(more).sum();
        assert!(
            strays <= 1,
            "`{lines}` put {strays} characters in controls it does not name: before {:?}, now {:?}",
            before.values,
            now.values
        );
        Some(Ran {
            stopped,
            before,
            now,
            took,
        })
    }

    /// `ran`, with a line that says what `lines` were answered with and how
    /// the window is after them. The outcome is `WORKS` for a window that is
    /// as `arrived` says, `REFUSED` for lines that were stopped with the
    /// controls as they were, `DID NOT ARRIVE` for lines that ran whole and
    /// changed nothing, and `DID SOMETHING ELSE` for ones that ran whole and
    /// left the window otherwise.
    pub fn measured(
        &mut self,
        what: &str,
        lines: &str,
        arrived: impl Fn(&Held, &Held) -> bool,
    ) -> Option<(&'static str, Ran)> {
        let ran = self.ran(lines, &arrived)?;
        let outcome = match &ran.stopped {
            Some(_) if ran.now.values == ran.before.values => "REFUSED",
            Some(_) => "REFUSED PART WAY",
            None if arrived(&ran.before, &ran.now) => "WORKS",
            None if ran.now == ran.before => "DID NOT ARRIVE",
            None => "DID SOMETHING ELSE",
        };
        let (lines, said) = (lines.replace('\n', "; "), ran.stopped.as_deref());
        let (said, now) = (said.unwrap_or_default(), self.says(&ran.now));
        println!("MEASURED: {what}: {outcome}: `{lines}` {said}\n  {now}");
        Some((outcome, ran))
    }

    /// Has `ask` do what `what` says, with none of offhand's checks, and
    /// prints its answer and how the window is after it.
    pub fn asked(&mut self, what: &str, ask: impl FnOnce(&Self) -> String) {
        let started = Instant::now();
        let answer = ask(self);
        let took = started.elapsed();
        sleep(Duration::from_millis(300));
        let now = self.held();
        let now = self.says(&now);
        println!("MEASURED: no check of offhand's, {what}: {answer} in {took:.0?}\n  {now}");
    }

    /// The ask offhand makes of an element of a page: the accessibility
    /// action that gives it the focus.
    pub fn takes(&self, name: &'static str) -> String {
        let Some(control) = self.control(name) else {
            return "it was not found".to_owned();
        };
        let legacy = uia::pattern(&control, UIA_LegacyIAccessiblePatternId);
        let asked = legacy.and_then(|legacy: IUIAutomationLegacyIAccessiblePattern| {
            // SAFETY: `legacy` is a live COM object, and the flag goes by value.
            unsafe { legacy.Select(SELFLAG_TAKEFOCUS as i32) }
        });
        format!("{asked:?}")
    }

    /// UI Automation's own `SetFocus`, which offhand makes of no element.
    pub fn focused(&self, name: &'static str) -> String {
        let asked = self
            .control(name)
            .map(|it| uia::call(Action::Focus, &it, ""));
        format!("{asked:?}")
    }

    /// One press of the key with the code `key` and the scan code `scan`,
    /// down and up, to the window that took a character.
    pub fn keyed(&self, key: usize, scan: isize) -> String {
        let inside = super::inside(self.window);
        let Some((site, _)) = inside
            .iter()
            .find(|(_, class)| class == "InputSiteWindowClass")
        else {
            return "no such window is inside it".to_owned();
        };
        // The release says that the key was down.
        let (key, down) = (WPARAM(key), 1 | (scan << 16));
        let up = down | (0b11 << 30);
        // SAFETY: the calls take their arguments by value; a handle that
        // names no window makes them fail.
        let posted = unsafe {
            let down = PostMessageW(Some(*site), WM_KEYDOWN, key, LPARAM(down));
            down.and_then(|()| PostMessageW(Some(*site), WM_KEYUP, key, LPARAM(up)))
        };
        format!("{posted:?}")
    }

    /// Each way of asking a control to take the keyboard, and a Tab for the
    /// window that takes the keys, with none of offhand's checks.
    pub fn asks(&mut self) {
        for name in ["First", "Go", "Second"] {
            let what = format!("{name} asked to take the focus through accessibility");
            self.asked(&what, |stand| stand.takes(name));
        }
        let what = "First asked through UI Automation's SetFocus";
        self.asked(what, |stand| stand.focused("First"));
        // Tab, with its scan code.
        let what = "Tab posted to InputSiteWindowClass";
        self.asked(what, |stand| stand.keyed(9, 0x0F));
    }
}
