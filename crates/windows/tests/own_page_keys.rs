//! Typed text and plain keys for a web page on a desktop of offhand's own,
//! through a background session. Ignored by default. Run the canary first
//! (see `foreground/canary.rs`), then by hand
//! `cargo test -p offhand-windows --test own_page_keys -- --ignored --nocapture`.
//!
//! It makes a desktop, starts Edge on it and nowhere else, on a profile of
//! its own in a temporary folder, showing a page it wrote into that
//! folder, and runs lines there. The page notes every key it is given and
//! how many characters its password field holds, so the test reads what a
//! key did without reading a password. Edge is started as in `own_browser`,
//! in a job of the test's own: `open` takes no `file:` address.
//!
//! Nothing here posts real input, and nothing comes onto the person's
//! screen but the watch window, in a corner, and at the end offhand's
//! question about the password field, which is in front for two seconds
//! and which nobody needs to answer. Until that question, a thread on the
//! person's desktop reads their window in front and the window that has
//! their keyboard every few milliseconds, and both must stay what they
//! were, so a person who changes windows while the test runs fails it.
//! The element names are the English ones.

#![cfg(windows)]

mod own_browser_edge;
mod own_desk;

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Limits, Safety, Watch};
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role};
use offhand_core::platform::{Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, edge, outlived, watch};
use own_desk::{all, desktops, find, in_front, runs, same_front, wait_for};

const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand page keys</title></head>
<body>
  <p><input type="text" aria-label="Field"></p>
  <p><input type="text" aria-label="Second"></p>
  <p><input type="password" aria-label="Secret"></p>
  <p><input type="text" aria-label="Jumper"></p>
  <p><button>Press me</button></p>
  <p><iframe title="Frame" srcdoc="<input type='text' aria-label='Inner'>"></iframe></p>
  <p id="keys">keys:</p>
  <p id="count">secret holds 0 characters</p>
  <script>
    const of = (name) => document.querySelector("[aria-label=" + name + "]");
    const keys = document.getElementById("keys");
    document.addEventListener("keydown", (e) => {
      keys.textContent += " " + e.key + "@" + (e.target.getAttribute("aria-label") || e.target.tagName);
    });
    document.querySelector("button").addEventListener("click", () => {
      keys.textContent += " [pressed]";
    });
    of("Secret").addEventListener("input", () => {
      document.getElementById("count").textContent =
        "secret holds " + of("Secret").value.length + " characters";
    });
    // Hands the keyboard on the moment it gets it.
    of("Jumper").addEventListener("focus", () => of("Second").focus());
  </script>
</body>
</html>
"##;

const BAR: (Role, &str) = (Role::TextField, "Address and search bar");
const FIELD: (Role, &str) = (Role::TextField, "Field");
const SECOND: (Role, &str) = (Role::TextField, "Second");
const SECRET: (Role, &str) = (Role::TextField, "Secret");
const JUMPER: (Role, &str) = (Role::TextField, "Jumper");
const INNER: (Role, &str) = (Role::TextField, "Inner");
const BUTTON: (Role, &str) = (Role::Button, "Press me");

/// How long offhand's question about the password field stays open.
const QUESTION: u32 = 2_000;

/// A background session on a desktop of offhand's own, bound to the window
/// of an Edge that shows `PAGE`, and the snapshot it last read.
struct Desk {
    platform: WindowsPlatform,
    session: Session,
    number: u64,
    elements: Vec<Element>,
    front: (usize, u32),
    /// The desktop's name, and the process of the Edge started on it.
    made: (String, u32),
}

impl Desk {
    fn observe(&mut self) {
        let read = self.session.observe(&mut self.platform);
        let (number, snapshot) = read.expect("the window is read");
        (self.number, self.elements) = (number, snapshot.elements().to_vec());
    }

    fn element(&self, (role, name): (Role, &str)) -> &Element {
        let named = |element: &&Element| element.role == role && element.name == name;
        let found = self.elements.iter().find(named);
        found.unwrap_or_else(|| panic!("the window has a {role:?} named {name:?}"))
    }

    /// What `of` held at the last `observe`.
    fn value(&self, of: (Role, &str)) -> String {
        self.element(of).value.clone().unwrap_or_default()
    }

    /// The page's own line that starts with `start`.
    fn line(&self, start: &str) -> &str {
        let starts = |element: &&Element| element.name.starts_with(start);
        let found = self.elements.iter().find(starts);
        &found.expect("the page has that line").name
    }

    /// Runs `lines`, with `{name}` as the number of the element of that
    /// name, against the snapshot last read.
    fn run(&mut self, lines: &str) -> BatchResult {
        let mut lines = lines.to_owned();
        for of in [BAR, FIELD, SECOND, SECRET, JUMPER, INNER, BUTTON] {
            let name = format!("{{{}}}", of.1);
            if lines.contains(&name) {
                lines = lines.replace(&name, &format!("#{}", self.element(of).id));
            }
        }
        let started = Instant::now();
        let parsed = parse_batch(&lines, 10).expect("the lines parse");
        let ran = self.session.run(&mut self.platform, self.number, &parsed);
        let ran = ran.expect("the batch runs");
        let short: String = lines.chars().take(60).collect();
        let stopped = ran.stopped.as_ref().map(|stop| stop.error.code);
        println!(
            "TIMING: {short:?}: {:.1} ms, stopped {stopped:?}",
            started.elapsed().as_secs_f64() * 1000.0
        );
        same_front(self.front);
        ran
    }

    /// Runs `lines`, which must run whole, and observes until `is` holds.
    fn does(&mut self, lines: &str, what: &str, is: impl Fn(&Self) -> bool) {
        assert_eq!(self.run(lines).stopped, None, "{lines}");
        let held = wait_for(|| {
            self.observe();
            is(self).then_some(())
        });
        let field = self.value(FIELD);
        assert!(held.is_some(), "{what}: the field holds {field:?}");
    }

    /// Runs `lines`, which must stop with `code`, waits for what a posted
    /// message would have done, and observes.
    fn refuses(&mut self, lines: &str, code: ErrorCode) -> String {
        let stop = self.run(lines).stopped;
        let error = stop.unwrap_or_else(|| panic!("{lines} ran")).error;
        assert_eq!(error.code, code, "{lines}: {error}");
        sleep(Duration::from_millis(300));
        self.observe();
        error.message
    }
}

/// Starts Edge on a desktop of its own, in `job`, with its profile in
/// `folder`, and binds a session to its window once the page is read.
fn desk(job: &Job, folder: &std::path::Path) -> Desk {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let shown = platform.show_own_desktop(&Watch::default());
    shown.expect("the watch window is made");
    let name = platform.own_desktop().expect("it has a desktop").to_owned();
    let pid = edge(job, &name, folder, PAGE).expect("Edge starts on the desktop of its own");
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("msedge");
    // Twice the ten seconds of `wait_for`: a first start on a new profile
    // is slow.
    let listed = (0..2).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows();
            let windows = windows.expect("the desktop's windows are listed");
            windows.into_iter().find(is_it)
        })
    });
    let window = listed.expect("Edge has a window on the desktop of its own");
    // Until the page and its frame are in the tree.
    let whole = |platform: &mut WindowsPlatform| {
        let root = platform.snapshot(window.handle).ok()?;
        let framed = all(&root).iter().any(|held| held.name == INNER.1);
        framed.then_some(root)
    };
    let read = (0..2).find_map(|_| wait_for(|| whole(&mut platform)));
    let field = find(&read.expect("the page is read"), FIELD.0, FIELD.1);
    assert!(field.capabilities.focus, "the field can take focus");
    assert!(field.capabilities.set_value, "the field can be written");
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    // The question closes soon, and a key the person is unlikely to press
    // twice is the one that would stop the session.
    let safety = Safety {
        confirm_millis: QUESTION,
        stop_key: "f9".to_owned(),
        ..Safety::default()
    };
    let limits = Limits::default();
    let mut session = Session::unbound(Mode::Background, rules, limits, Actions::default())
        .with_confirmation(&safety)
        .on_desktop(Desktop::Own)
        .expect("background mode takes the desktop");
    session.bind(window.handle).expect("the session had none");
    let mut desk = Desk {
        platform,
        session,
        number: 0,
        elements: Vec::new(),
        front,
        made: (name, pid),
    };
    desk.observe();
    desk
}

fn typed_and_keyed(desk: &mut Desk) {
    // A text with letters outside ASCII and outside the first 65536.
    let wanted = "offhand é ع ✓ 😀";
    desk.does(
        &format!("focus {{Field}}\ntype \"{wanted}\""),
        "typed",
        |desk| desk.value(FIELD) == wanted,
    );
    desk.does("focus {Field}\nkey backspace", "backspace", |desk| {
        desk.value(FIELD) == "offhand é ع ✓ "
    });
    desk.does("focus {Field}\nkey enter", "Enter is the page's", |desk| {
        desk.line("keys:").ends_with("Enter@Field")
    });
    println!("RAN: typed {wanted:?}, read it back; Backspace removed one; the page got Enter");

    // Three parts, with an ask before each.
    let long: String = ['o', 'é', 'ع', '7', ' ', 'Z']
        .iter()
        .cycle()
        .take(250)
        .collect();
    assert_eq!(desk.run("set {Field} \"\"").stopped, None);
    let lines = format!("focus {{Field}}\ntype \"{long}\"");
    desk.does(&lines, "250 characters", |desk| desk.value(FIELD) == long);
    println!("RAN: 250 characters were read back whole and in order");

    // The address bar takes the keyboard of the browser's window, and the
    // field still reads as the focused one of its page. Asked again, the
    // field gets its text and the bar none of it.
    desk.does(
        "focus {Address and search bar}\ntype \"zz\"",
        "the bar",
        |desk| desk.value(BAR).contains("zz"),
    );
    let bar = desk.value(BAR);
    let after = format!("{long}q");
    desk.does("focus {Field}\ntype \"q\"", "after the bar", |desk| {
        desk.value(FIELD) == after
    });
    assert_eq!(
        desk.value(BAR),
        bar,
        "the bar took a key meant for the page"
    );
    println!("RAN: after the address bar had the keyboard, the field took its text again");

    desk.does("focus {Inner}\ntype \"in\"", "a field of a frame", |desk| {
        desk.value(INNER) == "in"
    });
    desk.does("focus {Press me}\nkey enter", "Enter on a button", |desk| {
        desk.line("keys:").ends_with("[pressed]")
    });
    println!("RAN: a field of a frame took its text, and Enter pressed a button");
}

fn refused_with_nothing_posted(desk: &mut Desk) {
    let (field, keys) = (desk.value(FIELD), desk.line("keys:").to_owned());
    let unchanged = |desk: &Desk, line: &str| {
        assert_eq!(desk.value(FIELD), field, "{line}");
        assert_eq!(desk.value(SECOND), "", "{line}");
        assert_eq!(desk.value(JUMPER), "", "{line}");
        assert_eq!(desk.line("keys:"), keys, "{line}");
        assert_eq!(desk.line("secret holds"), "secret holds 0 characters");
    };

    // The page hands the keyboard on, so the field never reads as focused.
    let line = "focus {Jumper}\ntype \"x\"";
    let said = desk.refuses(line, ErrorCode::Refused);
    assert!(said.contains("keyboard of its page"), "{said}");
    unchanged(desk, line);
    for line in ["focus {Field}\nkey ctrl+a", "focus {Field}\nkey shift+a"] {
        desk.refuses(line, ErrorCode::NeedsDrive);
        unchanged(desk, line);
    }
    // A character goes to no button.
    desk.refuses("focus {Press me}\ntype \"s\"", ErrorCode::Refused);
    unchanged(desk, "type on a button");
    println!(
        "RAN: a field that hands the keyboard on, a key with a modifier and a letter for a \
              button were refused, and the page was given no key"
    );
}

/// The password field: the person is asked, and without their yes the
/// page's own count of its characters stays 0 and no other field changes.
fn a_password_field_is_asked_about(desk: &mut Desk) {
    let (field, keys) = (desk.value(FIELD), desk.line("keys:").to_owned());
    let started = Instant::now();
    let asked = desk.run("focus {Secret}\ntype \"x\"");
    let waited = started.elapsed();
    sleep(Duration::from_millis(300));
    desk.observe();
    let Some(stop) = asked.stopped else {
        println!("NOT VERIFIED: the person said yes to the question");
        return;
    };
    assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{}", stop.error);
    assert_eq!(desk.line("secret holds"), "secret holds 0 characters");
    assert_eq!(
        (desk.value(FIELD), desk.line("keys:")),
        (field, keys.as_str())
    );
    println!("RAN: the password field was asked about for {waited:.0?} and not typed into");
}

#[test]
#[ignore = "makes a desktop of its own and starts Edge on it, on a profile of its own"]
fn text_and_keys_reach_the_element_of_a_page_that_a_focus_line_named() {
    let folder = format!("offhand-own-page-keys-{}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let job = Job::new();
    let watched = watch(&job);
    let mut desk = desk(&job, &folder);
    typed_and_keyed(&mut desk);
    refused_with_nothing_posted(&mut desk);
    // The question is in front while it is open, so the watch ends first.
    let seen = watched.end();
    a_password_field_is_asked_about(&mut desk);
    let (front, (name, pid)) = (desk.front, desk.made.clone());
    drop(desk);
    job.end();
    drop(job);
    let ended = wait_for(|| (!runs(pid)).then_some(())).is_some();
    let gone = wait_for(|| (!desktops().contains(&name)).then_some(())).is_some();
    let outlived = outlived(&folder);
    let removed = || (std::fs::remove_dir_all(&folder).is_ok() || !folder.exists()).then_some(());
    let removed = wait_for(removed).is_some();
    println!(
        "RAN: in {} looks the person's (ms, window in front, window with the keyboard) was {:?}; \
         windows of this Edge among theirs: {:?}; {outlived:?} processes of Edge outlived the \
         job; the temporary folder was removed: {removed}",
        seen.looks, seen.person, seen.ours
    );
    assert_eq!(seen.person.len(), 1, "the person's front or focus changed");
    assert!(seen.ours.is_empty(), "a window of this Edge was theirs");
    assert!(ended && gone, "Edge ended: {ended}; {name} is gone: {gone}");
    same_front(front);
}
