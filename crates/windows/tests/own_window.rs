//! `window` lines on a desktop of offhand's own: move, resize, minimize,
//! maximize and restore, through a background session, each read back.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_window -- --ignored --nocapture`.
//!
//! Each test makes a desktop, opens Character Map on it and nowhere else,
//! and runs lines there. Nothing here posts input and nothing comes onto
//! the person's screen, not the watch window either: a thread on the
//! person's desktop reads their window in front and the window that has
//! their keyboard every few milliseconds from before the desktop is made
//! until after it is gone, and both must stay what they were, so a person
//! who changes windows while a test runs fails it. Each test ends by
//! holding that its Character Map ended and its desktop is gone.
//!
//! `window front` is here only as the line that desktop refuses. What it
//! does on the person's desktop is in `window_front`, which no run of
//! these tests starts.
//!
//! A test fails at its start, with nothing started, when a Character Map
//! is running already: `open` refuses to start a second one.

#![cfg(windows)]

mod own_desk;
mod own_input_person;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{Placed, Platform, Window, WindowState};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_windows::WindowsPlatform;
use own_desk::{desktops, find, in_front, runs, same_front, wait_for};
use own_input_person::{Watched, watch};

/// Held by each test: `open` starts no second Character Map while one runs.
static ALONE: Mutex<()> = Mutex::new(());

/// A background session on a desktop of offhand's own that the person is
/// not shown, with a Character Map open there as its window.
struct Desk {
    platform: WindowsPlatform,
    session: Session,
    window: Window,
    front: (usize, u32),
    watched: Watched,
    _alone: MutexGuard<'static, ()>,
}

fn desk() -> Desk {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (front, watched) = (in_front(), watch());
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let limits = Limits::default();
    let mut session = Session::unbound(Mode::Background, rules, limits, Actions::default())
        .on_desktop(Desktop::Own)
        .expect("background mode takes the desktop");
    let lines = parse_batch("open \"Character Map\"", 10).expect("the line parses");
    let opened = session.run(&mut platform, 0, &lines);
    assert_eq!(opened.expect("the batch runs").stopped, None);
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("charmap");
    let listed = wait_for(|| {
        let windows = platform.windows();
        let windows = windows.expect("the desktop's windows are listed");
        windows.into_iter().find(is_it)
    });
    let window = listed.expect("Character Map has a window on the desktop of its own");
    session.bind(window.handle).expect("the session had none");
    let mut desk = Desk {
        platform,
        session,
        window,
        front,
        watched,
        _alone: alone,
    };
    let now = desk.now();
    assert_eq!(now.state, WindowState::Normal, "{now:?}");
    assert!(!now.front, "no window is in front on that desktop");
    println!("RAN: Character Map opened as {:?}", now.bounds);
    desk
}

impl Desk {
    /// The window as Windows has it now, asked for nothing.
    fn now(&mut self) -> Placed {
        let read = self.platform.window(self.window.handle, None);
        read.expect("the window is read")
    }

    /// The window's rectangle in the list of that desktop's windows.
    fn listed(&mut self) -> Bounds {
        let windows = self.platform.windows().expect("the windows are listed");
        let mine = |window: &Window| window.handle == self.window.handle;
        let found = windows.into_iter().find(mine);
        found.expect("the window is still listed").bounds
    }

    /// Where a new snapshot has the "Select" button, counted from the top
    /// left of the window as it is listed.
    fn button(&mut self) -> (i32, i32) {
        let root = self.platform.snapshot(self.window.handle);
        let root = root.expect("the window is read");
        let button = find(&root, Role::Button, "Select").bounds;
        let (button, window) = (button.expect("the button has a place"), self.listed());
        (button.x - window.x, button.y - window.y)
    }

    /// Observes, runs `lines` against that snapshot and prints how long
    /// they took and how the window reads afterwards.
    fn run(&mut self, lines: &str) -> BatchResult {
        let read = self.session.observe(&mut self.platform);
        let number = read.expect("the window is read").0;
        let batch = parse_batch(lines, 10).expect("the lines parse");
        let started = Instant::now();
        let ran = self.session.run(&mut self.platform, number, &batch);
        let ran = ran.expect("the batch runs");
        let millis = started.elapsed().as_secs_f64() * 1000.0;
        let stopped = ran.stopped.as_ref().map(|stop| stop.error.to_string());
        let now = self.now();
        println!("TIMING: {lines:?}: {millis:.1} ms, stopped {stopped:?}, now {now:?}");
        same_front(self.front);
        ran
    }

    /// Runs `lines`, which must all run.
    fn ran(&mut self, lines: &str) -> Placed {
        let result = self.run(lines);
        assert_eq!(result.stopped, None, "{lines}");
        self.now()
    }

    /// Ends the desktop, and holds that the person's window in front and
    /// keyboard stayed theirs throughout and that nothing is left behind.
    fn end(mut self) {
        let name = self.platform.own_desktop();
        let name = name.expect("it has a desktop").to_owned();
        let apps = self.platform.apps().expect("the desktop's apps are listed");
        let pid = apps.first().expect("Character Map runs there").pid;
        drop(self.platform);
        let ended = wait_for(|| (!runs(pid)).then_some(()));
        assert!(ended.is_some(), "process {pid} outlived the platform");
        let gone = wait_for(|| (!desktops().contains(&name)).then_some(()));
        assert!(gone.is_some(), "{name} is still in {:?}", desktops());
        let looks = self.watched.same_throughout();
        same_front(self.front);
        println!(
            "RAN: the person's front window and keyboard focus were the same in {looks} looks"
        );
    }
}

fn place(bounds: Bounds) -> (i32, i32) {
    (bounds.x, bounds.y)
}

fn size(bounds: Bounds) -> (u32, u32) {
    (bounds.width, bounds.height)
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_window_is_moved_and_keeps_its_size() {
    let mut desk = desk();
    let (was, button) = (desk.now().bounds, desk.button());
    for to in [(40, 60), (was.x + 200, was.y + 100), (-20, 300)] {
        let now = desk.ran(&format!("window move {},{}", to.0, to.1));
        assert_eq!(place(now.bounds), to);
        assert_eq!(size(now.bounds), size(was), "a move changes no size");
        assert_eq!(now.state, WindowState::Normal);
        // The list of windows says the same, and a new snapshot has the
        // window's elements where the window now is.
        assert_eq!(desk.listed(), now.bounds);
        assert_eq!(desk.button(), button, "the elements moved with it");
    }
    // A place that would leave the window on no display is refused, and
    // the window stays.
    let before = desk.now();
    let off = desk.run("window move 30000,30000");
    let stop = off.stopped.expect("the line is refused");
    assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
    assert_eq!(desk.now(), before);
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_window_is_resized_or_the_answer_says_what_it_is() {
    let mut desk = desk();
    let was = desk.now().bounds;
    // Larger than it opened, and smaller than its title bar's buttons need.
    for asked in [(was.width + 120, was.height + 80), (90, 70)] {
        let result = desk.run(&format!("window resize {}x{}", asked.0, asked.1));
        let now = desk.now();
        assert_eq!(place(now.bounds), place(was), "a resize moves nothing");
        match result.stopped {
            None => assert_eq!(size(now.bounds), asked),
            Some(stop) => {
                // An app or a system that holds the window to a size: the
                // answer is the size it has, and never the one asked for.
                assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
                let is = format!("{} by {}", now.bounds.width, now.bounds.height);
                assert!(stop.error.message.contains(&is), "{}", stop.error);
                assert_ne!(size(now.bounds), asked);
            }
        }
        println!("RAN: asked {asked:?}, the window is {:?}", now.bounds);
    }
    // Back to the size it had, which it takes whatever it did above.
    let back = desk.ran(&format!("window resize {}x{}", was.width, was.height));
    assert_eq!(back.bounds, was);
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_window_is_minimized_and_restored_to_where_it_was() {
    let mut desk = desk();
    let was = desk.now();
    let minimized = desk.ran("window minimize");
    assert_eq!(minimized.state, WindowState::Minimized);
    // A second one changes nothing and is no error.
    assert_eq!(desk.ran("window minimize").state, WindowState::Minimized);
    // A minimized window is at no place a line can move it from.
    let moved = desk.run("window move 40,60");
    let stop = moved.stopped.expect("the line is refused");
    assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
    assert!(
        stop.error.message.contains("window restore"),
        "{}",
        stop.error
    );
    assert_eq!(desk.now().state, WindowState::Minimized);

    let restored = desk.ran("window restore");
    assert_eq!(restored, was, "the window is back where it was");
    assert_eq!(desk.listed(), was.bounds);
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_window_is_maximized_and_restored_to_where_it_was() {
    let mut desk = desk();
    let was = desk.now();
    let result = desk.run("window maximize");
    let now = desk.now();
    match result.stopped {
        None => {
            assert_eq!(now.state, WindowState::Maximized);
            assert_ne!(now.bounds, was.bounds, "a maximized window fills a display");
            let resized = desk.run("window resize 500x400");
            let stop = resized.stopped.expect("the line is refused");
            assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
        }
        Some(stop) => {
            // An app that does not maximize: the answer says how it is.
            assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
            assert_ne!(now.state, WindowState::Maximized);
        }
    }
    println!("RAN: maximize of {:?} left {now:?}", was.bounds);
    // From maximized, minimized and back: restore leaves it as it began.
    desk.ran("window minimize");
    let restored = desk.ran("window restore");
    assert_eq!(restored.state, WindowState::Normal);
    let restored = desk.ran("window restore");
    assert_eq!(restored, was, "the window is back where it was");
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn no_window_is_brought_to_the_front_there() {
    let mut desk = desk();
    let was = desk.now();
    let result = desk.run("window front\nwindow minimize");
    let stop = result.stopped.expect("the line is refused");
    assert_eq!((result.done, stop.line, result.dropped), (0, 1, 1));
    assert_eq!(stop.error.code, ErrorCode::Unsupported, "{}", stop.error);
    assert_eq!(desk.now(), was, "nothing was asked of the window");
    // The platform itself answers the same, to whoever asks it.
    let front = offhand_core::actions::WindowChange::Front;
    let asked = desk.platform.window(desk.window.handle, Some(front));
    assert_eq!(asked.expect_err("refused").code, ErrorCode::Unsupported);
    assert_eq!(desk.now(), was);
    desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_close_line_closes_an_app_of_that_desktop_unasked() {
    let mut desk = desk();
    let apps = desk.platform.apps().expect("the desktop's apps are listed");
    let pid = apps.first().expect("Character Map runs there").pid;
    let batch = parse_batch("close \"Character Map\"", 10).expect("the line parses");
    let started = Instant::now();
    let ran = desk.session.run(&mut desk.platform, 0, &batch);
    let ran = ran.expect("the batch runs");
    assert_eq!((ran.done, ran.stopped), (1, None));
    println!("TIMING: closed within {:?}", started.elapsed());
    let gone = desk.platform.window(desk.window.handle, None);
    assert_eq!(gone.expect_err("it is gone").code, ErrorCode::StaleRef);
    let ended = wait_for(|| (!runs(pid)).then_some(()));
    assert!(ended.is_some(), "process {pid} runs on");
    let looks = desk.watched.same_throughout();
    same_front(desk.front);
    println!("RAN: Character Map closed; the front window stayed the same in {looks} looks");
}
