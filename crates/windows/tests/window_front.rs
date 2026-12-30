//! `window front` on the person's desktop, both ways in one sitting: a
//! Character Map of the test's own is sent behind and brought to the
//! front through a drive session, first with the setting `drive.front_tap`
//! off, as it is by default, and then with it on. Ignored by default, and
//! for a person to run at their own desk, hands off the mouse and the
//! keyboard for the few seconds it takes:
//! `cargo test -p offhand-windows --test window_front -- --ignored --nocapture`.
//!
//! It runs on GitHub's Windows runner (`scripts/windows-desktop-tests.sh`),
//! where neither way was tried while the test began by minimizing its one
//! Character Map and restoring it: that one read as in front afterwards,
//! and one more opened over it did not come forward. So a second Character
//! Map is now opened right after the first, as `act_behind` opens two, of
//! which the second was the one in front there, and a window that is behind
//! another already is left as it is: `send_behind` prints what it did and
//! what has the front. No run at a person's desk is recorded. It changes
//! which window is in front, up to four times. With the setting on it
//! presses and releases Ctrl once,
//! marked as offhand's own, in whatever window is in front then, and
//! prints which app that was: a lone Ctrl is not nothing in every app
//! (rings around the pointer, Office's paste options, a screen reader that
//! stops speaking). It moves no pointer, types nothing, presses no "Copy"
//! and ends by stopping the Character Maps it started.
//!
//! The first way is the line as it is by default: one request, and no key.
//! The second must reach the key, whatever Windows answered the first, so
//! its first request for the front is not passed on: the session reads the
//! window as Windows has it, behind, and goes on to the key and the second
//! request, which is passed on. So the first way measures the request
//! alone, the second the request after the key, from the same window
//! behind the same one.
//!
//! What it tells: `PLAIN` and `TAP`, each with what the window was behind,
//! whether Windows gave the front and what has it afterwards, and `TAP`
//! with the app the key went to; or `NOT VERIFIED`, with what has the
//! front, when the window was behind no other. A line that ran is held to
//! a window that reads as in front; one that did not must say `refused`.
//! The setting is off by default on the orchestrator's call,
//! open to the owner: it may be turned on by default when `PLAIN` says
//! behind, `TAP` says in front, and the app that took the key showed
//! nothing.

#![cfg(windows)]

#[allow(dead_code)]
mod common;

use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use common::front::{NO_WINDOW, in_its_place};
use offhand_core::actions::{Key, WindowChange, parse_batch};
use offhand_core::config::{Actions, Drive, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{
    Answer, App, CaptureTarget, Captured, Display, ElementAction, ElementHandle, InputEvent,
    InputKey, Modifier, OpenTarget, PersonInput, PersonWatch, Placed, Platform, Posted, RawElement,
    Window, WindowHandle,
};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_windows::WindowsPlatform;

/// Character Map, stopped when the test ends, however it ends.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// The Windows platform, as the session sees it, with a record of the
/// input the session posts through it and of the app in front when a key
/// went down. While `withhold` is set, the next request for the front is
/// not passed on: it is answered with the window as Windows has it.
/// `fronts` is what was asked of the window, in order, each with whether
/// the window read as in front in the answer.
struct Watched {
    platform: WindowsPlatform,
    posted: Vec<InputEvent>,
    took_key: Vec<String>,
    withhold: bool,
    fronts: Vec<(Option<WindowChange>, bool)>,
}

impl Platform for Watched {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.platform.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.platform.snapshot(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.platform.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.platform.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.platform.act(element, action)
    }

    fn act_in_drive(&mut self, on: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.platform.act_in_drive(on, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        if matches!(event, InputEvent::KeyDown(_)) {
            let listed = self.platform.windows()?;
            let front = listed.into_iter().find(|window| window.focused);
            let app = front.map_or_else(|| "no window".to_owned(), |window| window.app);
            self.took_key.push(app);
        }
        self.posted.push(event.clone());
        self.platform.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.platform.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.platform.presses(key)
    }

    fn capture(&mut self, target: CaptureTarget) -> Result<Captured, Error> {
        self.platform.capture(target)
    }

    fn apps(&mut self) -> Result<Vec<App>, Error> {
        self.platform.apps()
    }

    fn displays(&mut self) -> Result<Vec<Display>, Error> {
        self.platform.displays()
    }

    fn open(&mut self, target: &OpenTarget, names: usize) -> Result<(), Error> {
        self.platform.open(target, names)
    }

    fn person_input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        self.platform.person_input(watch)
    }

    fn pictured(&mut self, window: WindowHandle, whole: Bounds) -> Bounds {
        self.platform.pictured(window, whole)
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.platform.shows_at(window, x, y)
    }

    fn element_at(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        self.platform.element_at(window, x, y)
    }

    fn shown_to_person(&mut self) -> bool {
        self.platform.shown_to_person()
    }

    fn post(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        self.platform.post(window, what)
    }

    fn window(&mut self, window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        if self.withhold && to == Some(WindowChange::Front) {
            self.withhold = false;
            return self.platform.window(window, None);
        }
        let placed = self.platform.window(window, to);
        if let Ok(placed) = &placed {
            self.fronts.push((to, placed.front));
        }
        placed
    }

    fn restore_takes_front(&mut self) -> bool {
        self.platform.restore_takes_front()
    }
}

fn listed(platform: &mut Watched) -> Vec<Window> {
    platform.windows().expect("the open windows are listed")
}

/// Starts a Character Map and waits for its window: the one of that app
/// that was not listed before.
fn character_map(platform: &mut Watched) -> (Started, WindowHandle) {
    let before: Vec<WindowHandle> = listed(platform).iter().map(|w| w.handle).collect();
    let process = Command::new("charmap.exe").spawn();
    let started = Started(process.expect("Windows ships Character Map"));
    let is_new = |window: &Window| {
        window.app.eq_ignore_ascii_case("charmap") && !before.contains(&window.handle)
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(window) = listed(platform).into_iter().find(is_new) {
            return (started, window.handle);
        }
        assert!(Instant::now() < deadline, "Character Map opens a window");
        sleep(Duration::from_millis(100));
    }
}

/// A drive session bound to `window`, with `drive` as its `[drive]`
/// settings.
fn session(window: WindowHandle, drive: &Drive) -> Session {
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
    let mut session = session.with_person(drive);
    session.bind(window).expect("the session had none");
    session
}

/// Observes, runs `lines` against that snapshot and prints how long they
/// took.
fn run(session: &mut Session, platform: &mut Watched, lines: &str) -> BatchResult {
    let number = session.observe(platform).expect("the window is read").0;
    let batch = parse_batch(lines, 10).expect("the lines parse");
    let started = Instant::now();
    let ran = session.run(platform, number, &batch);
    let ran = ran.expect("the batch runs");
    let millis = started.elapsed().as_secs_f64() * 1000.0;
    let stopped = ran.stopped.as_ref().map(|stop| stop.error.to_string());
    println!("TIMING: {lines:?}: {millis:.1} ms, stopped {stopped:?}");
    ran
}

/// What has the front, for a line: `ITSELF` for `window`, a window of an app
/// by that app's name (a cover is Character Map's too), or `NO_WINDOW`.
fn in_front_now(platform: &mut Watched, window: WindowHandle) -> String {
    let other = in_its_place(&mut platform.platform, window);
    other.unwrap_or_else(|| ITSELF.to_owned())
}

const ITSELF: &str = "the window itself";

/// Sees to it that `window` is behind another, and gives what has the front
/// then. A window that is behind another already is left as it is. One that
/// is in front is minimized, which hands the front to the next window, and
/// shown again without being activated. Where it has the front after that,
/// or no window has, one more Character Map is opened over it, kept in
/// `covers`, and Windows is left to bring that one forward, as
/// `foreground/apps.rs` does: nothing asks for the front and no input is
/// posted. Prints what was asked of the window and whether it was in front
/// after each. None, with a line that says what has the front, when the
/// window is behind no other after all that.
fn send_behind(
    session: &mut Session,
    platform: &mut Watched,
    window: WindowHandle,
    covers: &mut Vec<Started>,
) -> Option<String> {
    let behind = |front: &str| front != ITSELF && front != NO_WINDOW;
    let mut front = in_front_now(platform, window);
    if front == ITSELF {
        platform.fronts.clear();
        let sent = run(session, platform, "window minimize\nwindow restore");
        assert_eq!(sent.stopped, None, "the window is sent behind");
        // The next window takes the front a moment after the minimize.
        sleep(Duration::from_millis(500));
        front = in_front_now(platform, window);
        println!(
            "SENT BEHIND: asked, and in front after it: {:?}; the front has: {front}",
            platform.fronts
        );
    }
    if !behind(&front) {
        covers.push(character_map(platform).0);
        let deadline = Instant::now() + Duration::from_secs(3);
        while !behind(&in_front_now(platform, window)) && Instant::now() < deadline {
            sleep(Duration::from_millis(100));
        }
        front = in_front_now(platform, window);
        println!("COVERED: one more Character Map was opened; the front has: {front}");
    }
    if behind(&front) {
        println!("BEHIND: the window is behind another; the front has: {front}");
        return Some(front);
    }
    println!(
        "NOT VERIFIED: the front has {front} after what is printed above, so the window is \
         behind no other and there is none to bring forward"
    );
    None
}

/// Runs `window front` and holds the answer to what the window reads as
/// afterwards: no answer says "in front" that was not read back. True
/// when the window came to the front.
fn front(session: &mut Session, platform: &mut Watched, window: WindowHandle) -> bool {
    let result = run(session, platform, "window front");
    let now = platform.window(window, None).expect("the window is read");
    if let Some(stop) = &result.stopped {
        assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
        println!("STAYED BEHIND: {}", stop.error);
    }
    assert_eq!(result.stopped.is_none(), now.front, "{now:?}");
    now.front
}

const fn said(given: bool) -> &'static str {
    if given { "in front" } else { "behind" }
}

#[test]
#[ignore = "changes the window in front of the person's desktop and presses Ctrl there"]
fn a_window_behind_comes_to_the_front_with_and_without_the_key_or_the_answer_says_not() {
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let platform = platform.expect("UI Automation starts on a desktop");
    let mut platform = Watched {
        platform,
        posted: Vec::new(),
        took_key: Vec::new(),
        withhold: false,
        fronts: Vec::new(),
    };
    let (_started, window) = character_map(&mut platform);
    // One more right after it, as `act_behind` opens two: whichever is going
    // to come to the front does so within a moment.
    let mut covers = vec![character_map(&mut platform).0];
    sleep(Duration::from_secs(2));
    println!(
        "STARTED: the window and a Character Map after it; the front has: {}",
        in_front_now(&mut platform, window)
    );
    let off = Drive::default();
    assert!(!off.front_tap, "the setting is off by default");
    let on = Drive {
        front_tap: true,
        ..Drive::default()
    };
    let (mut plain, mut tapping) = (session(window, &off), session(window, &on));

    // The first way: the setting off, one request and no key.
    let Some(behind) = send_behind(&mut plain, &mut platform, window, &mut covers) else {
        return;
    };
    let given = front(&mut plain, &mut platform, window);
    assert!(platform.posted.is_empty(), "{:?}", platform.posted);
    println!(
        "PLAIN: one request, no key, from behind {behind}: the window came out {}; the front \
         has: {}",
        said(given),
        in_front_now(&mut platform, window)
    );

    // The second way: the setting on, and the first request held back so
    // that the session reads a refusal and presses the key.
    let Some(behind) = send_behind(&mut tapping, &mut platform, window, &mut covers) else {
        return;
    };
    platform.withhold = true;
    let given = front(&mut tapping, &mut platform, window);
    let has = in_front_now(&mut platform, window);
    assert!(
        !platform.withhold,
        "the first request was the one held back"
    );
    let ctrl = InputKey::Modifier(Modifier::Ctrl);
    let tapped = [InputEvent::KeyDown(ctrl), InputEvent::KeyUp(ctrl)];
    assert_eq!(platform.posted, tapped, "the key is reached and let go");
    println!(
        "TAP: from behind {behind}, Ctrl went to {:?}, then one request: the window came out {}; \
         the front has: {has}",
        platform.took_key,
        said(given)
    );
}
