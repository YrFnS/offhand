//! A measurement, not a check: the lines of drive mode that had never run
//! through a session with real input (issue 214). Ignored by default. It
//! moves the real pointer, presses its buttons, turns its wheel and presses
//! keys, so run it by hand and leave the mouse and the keyboard alone
//! meanwhile:
//! `cargo test -p offhand-windows --test drive_lines -- --ignored --nocapture`.
//!
//! It acts on a window of its own, which Windows PowerShell makes
//! (`drive_lines/window.ps1`): a field, a list, a track bar, a pad and a
//! button, none of which does anything but write what reached it into a line
//! of the window that the test reads back. Each case has a drive session of
//! its own, at the default risk rules, that may put no question to anybody,
//! and is one batch on that window:
//!
//! 1. a drag of the track bar's thumb, between two pixels of a picture;
//! 2. a double click on a word of the field;
//! 3. a right click and a middle click on the pad;
//! 4. the wheel down over the list, and the horizontal wheel there;
//! 5. Ctrl+A in the field, and Alt with the access key of the button;
//! 6. `type` while a second keyboard layout is the one of the window;
//! 7. the pointer to the first pixel of the screen. A line names a pixel of
//!    the window and no screen point, so the window is first moved, with
//!    `window move`, to where the part of it that shows begins at 0,0;
//! 8. a click and a right click while the system's mouse buttons are
//!    swapped, and the logo key (`drive_lines/system.rs`, which says what
//!    it changes and puts back);
//! 9. the wheel over a closed list, in a line and as a notch of the test's
//!    own (`drive_lines/list.rs`);
//! 10. clicks on a pixel of a picture: of a button, of one with a risk word,
//!     of nothing, of a smaller picture, and of a window that was moved,
//!     resized or covered since (`drive_lines/points.rs`). Nothing is held
//!     of 9 and 10.
//!
//! A case prints `RAN: <case>: <line> -> <what the window told>`, or
//! `REFUSED` with the words of a line that the session refused or would have
//! asked a person about, or `NOT VERIFIED` with the reason. Only this is
//! held, after every case has printed: a line that said it ran left a note in
//! the window, the typed text in the field, or the pointer on the pixel.
//!
//! The window is brought to the front with `window front`. Where Windows
//! refuses the front, that line presses and lets go of Ctrl once, in whatever
//! window is in front then (`drive.front_tap`, see `window_front.rs`). No
//! input is posted for a case whose window is not in front. No picture is
//! taken: the session is told of one that shows the window pixel for point.
//!
//! For case 6 a layout that is loaded already is used, or else the German
//! one is loaded and unloaded again when the test ends. The window's thread
//! is asked to change to it and back, which changes the layout of every app
//! for that moment where Windows keeps one for all of them.
//!
//! Left out: `open`, which `open.rs` runs. The pointer is put back where the
//! person had it.

#![cfg(windows)]

#[allow(dead_code)]
mod common;
#[path = "drive_lines/layout.rs"]
mod layout;
#[path = "drive_lines/list.rs"]
mod list;
#[path = "drive_lines/points.rs"]
mod points;
#[path = "drive_lines/system.rs"]
mod system;

use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use common::{all, desktop, front, wait_for, windows};
use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Config, Drive, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Element, Shown};
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

/// What the window's own line starts with.
const TOLD: &str = "told:";

/// The process that shows the window, stopped when the test ends, however it
/// ends, and where the person had the pointer, which is put back then.
struct Fixture(Child, Option<(i32, i32)>);

impl Drop for Fixture {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
        if let Some((x, y)) = self.1 {
            // SAFETY: the call takes two numbers and no pointer.
            _ = unsafe { SetCursorPos(x, y) };
        }
    }
}

fn pointer() -> Option<(i32, i32)> {
    let mut at = POINT::default();
    // SAFETY: `at` is a live `POINT`, which the call fills in.
    let read = unsafe { GetCursorPos(&raw mut at) };
    read.ok().map(|()| (at.x, at.y))
}

/// What a case writes its lines from: the snapshot they run against, the
/// window's rectangle, and the picture the session was told of.
struct Look {
    number: u64,
    elements: Vec<Element>,
    whole: Bounds,
    shown: Shown,
}

impl Look {
    fn element(&self, name: &str) -> &Element {
        let named = self.elements.iter().find(|element| element.name == name);
        named.unwrap_or_else(|| panic!("the window has {name:?}"))
    }

    /// The element called `name` as a line writes it, by its number.
    fn id(&self, name: &str) -> String {
        format!("#{}", self.element(name).id)
    }

    /// The pixel of the picture that is `right` and `down` hundredths of the
    /// way across the element called `name`.
    fn pixel(&self, name: &str, (right, down): (u32, u32)) -> String {
        let at = self.element(name).bounds.expect("it has a place on screen");
        let along = |start: i32, size: u32, share: u32, from: i32| {
            i64::from(start) - i64::from(from) + i64::from(size * share / 100)
        };
        let of = self.shown.bounds;
        let x = along(at.x, at.width, right, of.x);
        format!("{x},{}", along(at.y, at.height, down, of.y))
    }
}

/// The window, and the cases whose line said it ran with nothing to show it.
struct Desk {
    platform: WindowsPlatform,
    window: WindowHandle,
    failed: Vec<String>,
    /// Risk words that the next session has beside the default ones.
    words: Vec<String>,
}

impl Desk {
    /// What the window has told so far. It ends the life of a session's
    /// snapshot, so it is asked before a session reads and after it ran.
    fn told(&mut self) -> String {
        let read = wait_for(|| {
            let root = self.platform.snapshot(self.window).ok()?;
            let mut names = all(&root).into_iter().map(|element| element.name.as_str());
            names.find_map(|name| name.strip_prefix(TOLD).map(str::to_owned))
        });
        read.expect("the window has the line it tells in")
    }

    /// What the window told after the first `before` bytes of its line, once
    /// it has told something and what follows that had time to come.
    fn news(&mut self, before: usize) -> String {
        _ = wait_for(|| (self.told().len() > before).then_some(()));
        sleep(Duration::from_millis(300));
        let told = self.told();
        told.get(before..).unwrap_or(&told).trim().to_owned()
    }

    /// A drive session on the window, with the window in front. None, with
    /// a line that says so, where Windows does not bring it there.
    fn begin(&mut self, case: &str) -> Option<Session> {
        let mut config = Config::default();
        config.safety.risk_words.append(&mut self.words);
        let rules = config.risk_rules().expect("the rules are valid");
        let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
        // Windows does not give the front to a program in the background, as
        // this is after other tests, without a key.
        let drive = Drive {
            front_tap: true,
            ..Drive::default()
        };
        // Nobody is at a runner to answer a question, so none is put.
        let mut session = session.with_person(&drive).with_questions(0);
        session.bind(self.window).expect("the session had none");
        let mut went = "was not needed".to_owned();
        if front(&mut self.platform) != Some(self.window) {
            let number = self.look(&mut session).number;
            let stopped = self.run(&mut session, number, "window front");
            went = stopped.map_or_else(|| "ran".to_owned(), |error| format!("stopped: {error}"));
        }
        if front(&mut self.platform) == Some(self.window) {
            return Some(session);
        }
        println!(
            "NOT VERIFIED: {case}: the window is not in front, so no input was posted; `window \
             front` {went}"
        );
        None
    }

    /// Reads the window into a new snapshot of `session`, and tells it of a
    /// picture that shows the part of the window that shows, pixel for point.
    fn look(&mut self, session: &mut Session) -> Look {
        let read = wait_for(|| {
            let (number, snapshot) = session.observe(&mut self.platform).ok()?;
            Some((number, snapshot.elements().to_vec()))
        });
        let (number, elements) = read.expect("the window is read");
        let listed = windows(&mut self.platform);
        let listed = listed.iter().find(|listed| listed.handle == self.window);
        let whole = listed.expect("the window is listed").bounds;
        let bounds = self.platform.pictured(self.window, whole);
        let shown = Shown {
            bounds,
            width: bounds.width,
            height: bounds.height,
        };
        session.pictured(shown);
        Look {
            number,
            elements,
            whole,
            shown,
        }
    }

    /// Runs `lines` against snapshot `number`. What stopped them, or None
    /// when every one ran.
    fn run(&mut self, session: &mut Session, number: u64, lines: &str) -> Option<Error> {
        let batch = parse_batch(lines, 10).expect("the lines parse");
        match session.run(&mut self.platform, number, &batch) {
            Ok(ran) => ran.stopped.map(|stop| stop.error),
            Err(error) => Some(error),
        }
    }

    /// `run`, which prints what stopped the lines of `case`: `REFUSED` for
    /// what a session refuses or asks a person about, which is by design.
    /// True when every line ran.
    fn runs(&mut self, session: &mut Session, look: &Look, case: &str, lines: &str) -> bool {
        let Some(error) = self.run(session, look.number, lines) else {
            return true;
        };
        let by_design = [ErrorCode::Refused, ErrorCode::NeedsConfirm].contains(&error.code);
        let said = if by_design { "REFUSED" } else { "NOT VERIFIED" };
        let (line, code) = (written(lines), error.code.as_str());
        println!("{said}: {case}: `{line}` stopped with {code}: {error}");
        false
    }

    /// One case: the lines `write` makes of a look at the window, and what
    /// the window told while they ran.
    fn noted(&mut self, case: &str, write: impl FnOnce(&Look) -> String) {
        let Some(mut session) = self.begin(case) else {
            return;
        };
        let before = self.told().len();
        let look = self.look(&mut session);
        let lines = write(&look);
        if !self.runs(&mut session, &look, case, &lines) {
            return;
        }
        let news = self.news(before);
        let paused = if session.paused() {
            "; the session is paused now"
        } else {
            ""
        };
        let told = if news.is_empty() { "nothing" } else { &news };
        println!("RAN: {case}: `{}` -> {told}{paused}", written(&lines));
        if news.is_empty() {
            self.failed.push(case.to_owned());
        }
    }

    /// Case 7.
    fn first_pixel(&mut self) {
        let case = "the pointer to the first pixel of the screen";
        let Some(mut session) = self.begin(case) else {
            return;
        };
        let look = self.look(&mut session);
        // Windows puts a border around a window that can be resized, which
        // belongs to its rectangle and shows nothing.
        let (whole, shows) = (look.whole, look.shown.bounds);
        let to = format!("window move {},{}", whole.x - shows.x, whole.y - shows.y);
        if !self.runs(&mut session, &look, case, &to) {
            return;
        }
        let look = self.look(&mut session);
        let starts = (look.shown.bounds.x, look.shown.bounds.y);
        if starts != (0, 0) {
            println!(
                "NOT VERIFIED: {case}: after `{to}` the part of the window that shows starts at \
                 {starts:?}, so no pixel of its picture is the first of the screen"
            );
            return;
        }
        if !self.runs(&mut session, &look, case, "move 0,0") {
            return;
        }
        let first = Some((0, 0));
        let at = wait_for(|| pointer().filter(|at| Some(*at) == first)).or_else(pointer);
        println!("RAN: {case}: `{to} | move 0,0` -> the pointer is at {at:?}");
        if at != first {
            self.failed.push(case.to_owned());
        }
    }
}

/// The lines of a batch on one line.
fn written(lines: &str) -> String {
    lines.replace('\n', " | ")
}

#[test]
#[ignore = "posts real mouse and keyboard input into a window of its own on the real desktop, \
            and swaps the system's mouse buttons for two of its lines"]
fn the_drive_lines_that_had_never_run_leave_their_mark_in_a_window_of_the_tests_own() {
    let (_alone, mut platform) = desktop();
    // Before the window, so that it is dropped after it.
    let mut loaded = layout::Loaded(None);
    let shown = Command::new("powershell.exe")
        .args(["-NoProfile", "-Sta", "-Command"])
        .arg(include_str!("drive_lines/window.ps1"))
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .spawn();
    let _fixture = Fixture(shown.expect("Windows ships PowerShell"), pointer());
    // On GitHub's runner PowerShell twice showed no window within 30 s.
    let window = (0..6).find_map(|_| {
        let mut listed = || windows(&mut platform).into_iter();
        wait_for(|| listed().find(|window| window.title == "offhand drive lines"))
    });
    let window = window.expect("the window is shown").handle;
    let mut desk = Desk {
        platform,
        window,
        failed: Vec::new(),
        words: Vec::new(),
    };
    // The thumb is at the left end, where 5 hundredths of the bar are on it.
    desk.noted("a drag of the track bar's thumb", |look| {
        let (from, to) = (look.pixel("Bar", (5, 30)), look.pixel("Bar", (60, 30)));
        format!("drag {from} {to}")
    });
    desk.noted("a double click on a word", |look| {
        format!("click {} double", look.id("Text"))
    });
    for button in ["right", "middle"] {
        desk.noted(&format!("a {button} click"), |look| {
            format!("click {} {button}", look.id("Pad"))
        });
    }
    for (case, way) in [
        ("the wheel down", "down"),
        ("the horizontal wheel", "right"),
    ] {
        desk.noted(case, |look| format!("scroll {} {way}", look.id("List")));
    }
    let key =
        |key: &'static str| move |look: &Look| format!("focus {}\nkey {key}", look.id("Text"));
    desk.noted("Ctrl with a letter", key("ctrl+a"));
    layout::second(&mut desk, &mut loaded);
    // After the typing: should Alt leave a menu open, that takes every key.
    desk.noted("Alt with a button's access key", key("alt+t"));
    list::closed(&mut desk);
    // Before the window goes to the corner of the screen: these move it too.
    points::pixels(&mut desk);
    desk.first_pixel();
    system::swapped(&mut desk);
    // Last: it may leave the window maximized.
    system::logo(&mut desk);
    assert!(
        desk.failed.is_empty(),
        "these lines said they ran, and nothing showed that they had: {:#?}",
        desk.failed
    );
}
