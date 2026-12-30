//! `set`, `type` and `key` lines of a session for the controls of a WinUI 3
//! window, on a desktop of offhand's own: which of them the controls take,
//! and what the others are stopped with. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_winui_lines -- --ignored --nocapture`.
//!
//! It measures, and holds offhand to no answer. Each line that starts
//! `MEASURED:` says what a line was answered with, then what the two fields
//! hold, what the window itself tells (which control has its keyboard,
//! whether it is the active window, how often its button was pressed and the
//! last key that came down in it), and which control UI Automation says has
//! the keyboard. The outcomes: `WORKS` is a window that is as the line says,
//! `REFUSED` a line that was stopped with the fields as they were, `DID NOT
//! ARRIVE` one that ran whole and changed nothing, and `DID SOMETHING ELSE`
//! one that ran whole and left the window otherwise, as with a character in
//! another field than the one named. `NOT VERIFIED` stands where no
//! stand-in was built or shown, with what the build or Windows said of it.
//!
//! The last lines are no measurement of offhand: each asks a control to take
//! the keyboard in a way that posts nothing to another app, with none of
//! offhand's checks, and says what the window told after it.
//!
//! The window is one of a stand-in that the .NET SDK builds here from the
//! Windows App SDK (`own_winui`), in a job that ends with the test. Nothing
//! of it comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
#[allow(dead_code)]
mod own_mouse_desk;
mod own_winui;
#[allow(dead_code)]
#[path = "foreground/uia.rs"]
mod uia;

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::platform::WindowHandle;
use own_browser_edge::{Job, start};
use own_desk::{desktops, wait_for};
use own_mouse_desk::{Desk, own_platform};
use uia::{Action, By, Uia};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{
    IUIAutomationLegacyIAccessiblePattern, SELFLAG_TAKEFOCUS, UIA_ButtonControlTypeId,
    UIA_EditControlTypeId, UIA_LegacyIAccessiblePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN, WM_KEYUP};

const NOT_RUN: &str = "NOT VERIFIED: set, type and key on a control of a WinUI window";

/// What the field First holds, what Second holds, and what the window tells.
type Held = (String, String, String);

/// A session on the stand-in's window, and UI Automation asked directly,
/// with `AutoSetFocus` off as offhand has it.
struct Stand {
    desk: Desk,
    uia: Uia,
    window: WindowHandle,
}

impl Stand {
    fn hwnd(&self) -> HWND {
        HWND(self.window.0 as usize as *mut _)
    }

    /// The control called `name`, as UI Automation finds it now.
    fn control(&self, name: &'static str) -> Option<uia::Element> {
        let kind = match name {
            "Go" => UIA_ButtonControlTypeId,
            _ => UIA_EditControlTypeId,
        };
        self.uia.first(self.hwnd(), By::Named(kind, name))
    }

    fn held(&mut self) -> Held {
        self.desk.observe();
        let value = |name| self.desk.element(name).value.clone().unwrap_or_default();
        (value("First"), value("Second"), self.desk.told().to_owned())
    }

    /// `held` in words, and which control UI Automation says has the keyboard.
    fn says(&self, (first, second, told): &Held) -> String {
        let has = ["First", "Second", "Go"].map(|name| {
            let has = self.control(name).map(|it| uia::state(Action::Focus, &it));
            format!("{name} {has:?}")
        });
        format!(
            "First holds {first:?}, Second holds {second:?}; the window tells{told:?}; UI \
             Automation says of having the keyboard: {}",
            has.join(", ")
        )
    }

    /// Runs `lines` and prints what they were answered with and how the
    /// window is after them. `arrived` says of how it was before and how it
    /// is now whether the lines did what they say.
    fn measured(&mut self, what: &str, lines: &str, arrived: impl Fn(&Held, &Held) -> bool) {
        let before = self.held();
        let stopped = self.desk.run(lines).stopped.map(|stop| {
            let (line, code) = (stop.line, stop.error.code.as_str());
            format!("stopped at line {line} with {code}: {}", stop.error)
        });
        // A posted key is queued, not answered: the window has two seconds.
        let mut now = self.held();
        for _ in 0..20 {
            if stopped.is_some() || arrived(&before, &now) {
                break;
            }
            sleep(Duration::from_millis(100));
            now = self.held();
        }
        let fields = |held: &Held| (held.0.clone(), held.1.clone());
        let outcome = match &stopped {
            Some(_) if fields(&now) == fields(&before) => "REFUSED",
            Some(_) => "REFUSED PART WAY",
            None if arrived(&before, &now) => "WORKS",
            None if now == before => "DID NOT ARRIVE",
            None => "DID SOMETHING ELSE",
        };
        let (lines, said) = (lines.replace('\n', "; "), stopped.unwrap_or_default());
        let now = self.says(&now);
        println!("MEASURED: {what}: {outcome}: `{lines}` {said}\n  {now}");
    }

    /// Has `ask` do what `what` says, with none of offhand's checks, and
    /// prints its answer and how the window is after it.
    fn asked(&mut self, what: &str, ask: impl FnOnce(&Self) -> String) {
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
    fn takes(&self, name: &'static str) -> String {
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
    fn focused(&self, name: &'static str) -> String {
        let asked = self
            .control(name)
            .map(|it| uia::call(Action::Focus, &it, ""));
        format!("{asked:?}")
    }

    /// The Tab key, down and up, to the window that took a character.
    fn tabbed(&self) -> String {
        let inside = own_winui::inside(self.window);
        let Some((site, _)) = inside
            .iter()
            .find(|(_, class)| class == "InputSiteWindowClass")
        else {
            return "no such window is inside it".to_owned();
        };
        // One press, with the scan code of Tab; the release says it was down.
        let (tab, down) = (WPARAM(9), 1 | (0x0F << 16));
        let up = down | (0b11 << 30);
        // SAFETY: the calls take their arguments by value; a handle that
        // names no window makes them fail.
        let posted = unsafe {
            let down = PostMessageW(Some(*site), WM_KEYDOWN, tab, LPARAM(down));
            down.and_then(|()| PostMessageW(Some(*site), WM_KEYUP, tab, LPARAM(up)))
        };
        format!("{posted:?}")
    }

    fn lines(&mut self) {
        let with = |before: &str, more: &str| format!("{before}{more}");
        self.measured("set", "set {First} \"one\"", |_, now| now.0 == "one");
        let lines = "focus {Second}\ntype \"two\"";
        let what = "type, for the field that has not the keyboard";
        self.measured(what, lines, |before, now| {
            now.1 == with(&before.1, "two") && now.0 == before.0
        });
        self.measured(
            "key, a character",
            "focus {Second}\nkey x",
            |before, now| now.1 == with(&before.1, "x") && now.0 == before.0,
        );
        let lines = "focus {First}\nkey end\nkey backspace";
        self.measured("key, by its name", lines, |before, now| {
            let mut less = before.0.clone();
            less.pop().is_some() && now.0 == less && now.1 == before.1
        });
        let lines = "focus {First}\ntype \"é😀\"";
        self.measured("type, outside ASCII", lines, |before, now| {
            now.0 == with(&before.0, "é😀") && now.1 == before.1
        });
        let moved = |to: &'static str| move |_: &Held, now: &Held| now.2.contains(to);
        let lines = "focus {First}\nkey tab";
        self.measured("key tab", lines, moved("keyboard in Second"));
        let lines = "focus {Second}\nkey shift+tab";
        self.measured("key, with shift", lines, moved("keyboard in First"));
        let pressed = |times: &'static str| {
            move |before: &Held, now: &Held| !before.2.contains(times) && now.2.contains(times)
        };
        let lines = "focus {Go}\nkey enter";
        self.measured("key enter, on the button", lines, pressed("pressed 1"));
        let lines = "focus {Go}\nkey space";
        self.measured("key space, on the button", lines, pressed("pressed 2"));
        let lines = "focus {Second}\nkey ctrl+a\ntype \"z\"";
        self.measured("key, with ctrl", lines, |before, now| {
            now.1 == "z" && now.0 == before.0
        });
    }

    fn asks(&mut self) {
        for name in ["First", "Go", "Second"] {
            let what = format!("{name} asked to take the focus through accessibility");
            self.asked(&what, |stand| stand.takes(name));
        }
        let what = "First asked through UI Automation's SetFocus";
        self.asked(what, |stand| stand.focused("First"));
        self.asked("Tab posted to InputSiteWindowClass", Self::tabbed);
    }
}

#[test]
#[ignore = "makes a desktop of its own, builds a WinUI 3 app with the .NET SDK and starts it there"]
fn set_type_and_key_on_the_controls_of_a_winui_window_work_or_say_why_not() {
    let program = match own_winui::built() {
        Ok(program) => program,
        Err(why) => {
            println!("{NOT_RUN}: {why}");
            return;
        }
    };
    let mut platform = own_platform();
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let began = Instant::now();
    let process = start(&job, &desktop, &program, "").expect("the stand-in starts");
    let Some(window) = own_winui::shown(&mut platform, process) else {
        let waited = began.elapsed();
        let why = own_winui::unshown(&mut platform, process, &program);
        println!("{NOT_RUN}: the stand-in showed no window in {waited:.0?}: {why}");
        return;
    };
    let took = began.elapsed();
    println!("RAN: the stand-in's window was listed {took:.2?} after its start");
    let classes: Vec<String> = own_winui::inside(window).into_iter().map(|w| w.1).collect();
    println!("RAN: the windows inside it are of the classes {classes:?}");

    let (desk, uia) = (Desk::new(platform, window), Uia::new(false));
    let mut stand = Stand { desk, uia, window };
    // A window is listed before it has drawn what is in it.
    let parts = ["\"First\"", "\"Second\"", "\"Go\"", "\"told:"];
    let whole = wait_for(|| {
        stand.desk.observe();
        let whole = parts.iter().all(|part| stand.desk.text.contains(part));
        whole.then_some(())
    });
    println!("RAN: the window lists:\n{}", stand.desk.text);
    if whole.is_some() {
        let above = stand
            .control("First")
            .map(|it| stand.uia.above(&it, stand.hwnd()));
        println!("RAN: of the field First, {above:?}");
        println!(
            "RAN: the window's thread has, {}",
            own_winui::thread_has(window)
        );
        stand.lines();
        stand.asks();
        println!(
            "RAN: the window's thread has, {}",
            own_winui::thread_has(window)
        );
    } else {
        println!("{NOT_RUN}: its window lists no First, Second, Go and line told:");
    }

    let Stand { desk, uia, .. } = stand;
    drop((uia, job));
    desk.end();
    let gone = wait_for(|| (!desktops().contains(&desktop)).then_some(()));
    assert!(gone.is_some(), "{desktop} is still in {:?}", desktops());
}
