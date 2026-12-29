//! A background session on a window of a desktop of offhand's own, for the
//! tests of what the mouse does there. Nothing comes onto the person's
//! screen, the watch window neither: the test itself says that they are
//! shown the desktop, and answers for them (`unseen`). A thread on their
//! desktop holds that their window in front, their keyboard and their
//! pointer stayed theirs: a person who changes windows while a test runs
//! fails it.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Filter, Role, Shown};
use offhand_core::platform::{CaptureTarget, Platform, Window, WindowHandle};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_windows::WindowsPlatform;
use unseen::Unseen;

use crate::own_browser_edge::{Job, start};
use crate::own_desk::probe::{front, step};
use crate::own_desk::{desktops, in_front, same_front, wait_for};
use crate::own_input_person::{Watched, watch};

mod unseen;

/// The session, its window, and the snapshot and the picture last taken.
pub struct Desk {
    pub platform: Unseen,
    session: Session,
    window: WindowHandle,
    number: u64,
    elements: Vec<Element>,
    /// The snapshot as an agent reads it.
    pub text: String,
    picture: Option<Shown>,
    front: (usize, u32),
    watched: Watched,
}

/// The first window on the platform's desktop that `is_it` knows. A first
/// start of an app can take longer than one wait.
pub fn shown(platform: &mut WindowsPlatform, is_it: impl Fn(&Window) -> bool) -> WindowHandle {
    let mut listed = || platform.windows().ok()?.into_iter().find(&is_it);
    let window = (0..3).find_map(|_| wait_for(&mut listed));
    let all = platform.windows().map(|all| {
        let said = |window: Window| (window.app, window.title, window.bounds);
        all.into_iter().map(said).collect::<Vec<_>>()
    });
    step(&format!("the desktop's windows are {all:?}"));
    window.expect("the app shows its window").handle
}

/// Has a Windows PowerShell on a desktop of offhand's own run `script`,
/// which must show a window called "stand-in", hands `run` a session on that
/// window, and ends both.
pub fn stand_in(script: &str, run: impl FnOnce(&mut Desk)) {
    step(&format!("start; in front: {}", front()));
    let mut platform = own_platform();
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    step(&format!(
        "the desktop is {desktop}; Windows PowerShell starts on it"
    ));
    let job = Job::new();
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    let shell = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script = script.replace('"', "\\\"");
    let arguments = format!("-NoProfile -Sta -Command \"{script}\"");
    start(&job, &desktop, &shell, &arguments).expect("the stand-in starts");
    let window = shown(&mut platform, |window| window.title == "stand-in");
    let mut desk = Desk::new(platform, window);
    step(&format!(
        "the session is on the window, which reads:\n{}",
        desk.text
    ));
    run(&mut desk);
    step(&format!("the test's lines are done; in front: {}", front()));
    drop(job);
    desk.end();
    let gone = wait_for(|| (!desktops().contains(&desktop)).then_some(()));
    assert!(gone.is_some(), "{desktop} is still in {:?}", desktops());
}

pub fn own_platform() -> WindowsPlatform {
    WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts")
}

impl Desk {
    pub fn new(platform: WindowsPlatform, window: WindowHandle) -> Self {
        let (front, watched) = (in_front(), watch());
        let risky = ["send", "delete", "pay"].map(str::to_owned);
        let rules = RiskRules::new(&risky, &[], &[]).expect("a word is a valid rule");
        let (limits, actions) = (Limits::default(), Actions::default());
        let mut session = Session::unbound(Mode::Background, rules, limits, actions)
            .on_desktop(Desktop::Own)
            .expect("background mode takes the desktop");
        session.bind(window).expect("the session had none");
        let mut desk = Self {
            platform: Unseen::new(platform),
            session,
            window,
            number: 0,
            elements: Vec::new(),
            text: String::new(),
            picture: None,
            front,
            watched,
        };
        desk.observe();
        desk
    }

    pub fn observe(&mut self) {
        // A read can fail while an app redraws itself or a menu closes.
        let read = wait_for(|| {
            let (number, snapshot) = self.session.observe(&mut self.platform).ok()?;
            let view = snapshot.view(&Filter::default(), &Limits::default());
            Some((number, view.ok()?.to_text(), snapshot.elements().to_vec()))
        });
        (self.number, self.text, self.elements) = read.expect("the window is read");
        self.picture = None;
    }

    /// The first element called `name`, and a text only when no other is.
    pub fn element(&self, name: &str) -> &Element {
        let mut named = self.elements.iter().filter(|element| element.name == name);
        let first = named.clone().next();
        let found = named.find(|element| element.role != Role::Text).or(first);
        found.unwrap_or_else(|| panic!("no {name:?} in:\n{}", self.text))
    }

    /// The pixel of a picture of the window that is `right` and `down` of
    /// the way across the element called `name`, both from 0 to 1.
    fn pixel(&mut self, name: &str, (right, down): (f64, f64)) -> (u32, u32) {
        let at = self.element(name).bounds;
        let at = at.unwrap_or_else(|| panic!("{name:?} has no place"));
        let shown = self.picture.unwrap_or_else(|| {
            let target = CaptureTarget::Window(self.window);
            let taken = self.platform.capture(target);
            let taken = taken.expect("the window is captured");
            let shown = Shown {
                bounds: taken.bounds,
                width: taken.width,
                height: taken.height,
            };
            self.session.pictured(shown);
            shown
        });
        self.picture = Some(shown);
        let along = |start: i32, size: u32, share: f64, from: i32, points: u32, pixels: u32| {
            let point = f64::from(start - from) + f64::from(size) * share;
            (point * f64::from(pixels) / f64::from(points)) as u32
        };
        let of = shown.bounds;
        (
            along(at.x, at.width, right, of.x, of.width, shown.width),
            along(at.y, at.height, down, of.y, of.height, shown.height),
        )
    }

    /// `lines` with each `{name}` as the number of that element, and each
    /// `{name@right,down}` as a pixel of it (`pixel`).
    fn filled(&mut self, lines: &str) -> String {
        let mut filled = String::new();
        let mut rest = lines;
        while let Some((before, after)) = rest.split_once('{') {
            let (named, after) = after.split_once('}').expect("each brace closes");
            filled.push_str(before);
            if let Some((name, share)) = named.split_once('@') {
                let (right, down) = share.split_once(',').expect("two shares");
                let share = |text: &str| text.parse().expect("a share is a number");
                let (x, y) = self.pixel(name, (share(right), share(down)));
                filled.push_str(&format!("{x},{y}"));
            } else {
                filled.push_str(&format!("#{}", self.element(named).id));
            }
            rest = after;
        }
        filled + rest
    }

    /// Runs `lines` against the snapshot last read. A place is written
    /// `{name}` or `{name@right,down}` (`filled`).
    pub fn run(&mut self, lines: &str) -> BatchResult {
        let filled = self.filled(lines);
        let batch = parse_batch(&filled, 10).expect("the lines parse");
        let started = Instant::now();
        let ran = self.session.run(&mut self.platform, self.number, &batch);
        let ran = ran.expect("the batch runs");
        println!("{lines}: {:.1?}, {:?}", started.elapsed(), ran.screen);
        ran
    }

    /// What `lines`, which must not run whole, are stopped with.
    pub fn stops(&mut self, lines: &str) -> Error {
        let stopped = self.run(lines).stopped;
        stopped.unwrap_or_else(|| panic!("{lines} ran")).error
    }

    /// Runs `lines`, which must run whole, and observes until `is` holds.
    pub fn does(&mut self, lines: &str, is: impl Fn(&Self) -> bool) {
        assert_eq!(self.run(lines).stopped, None, "{lines}");
        self.until(lines, is);
    }

    pub fn until(&mut self, what: &str, is: impl Fn(&Self) -> bool) {
        let held = wait_for(|| {
            self.observe();
            is(self).then_some(())
        });
        assert!(held.is_some(), "{what}:\n{}", self.text);
    }

    /// What the app's own line, which starts with "told:", says after it.
    pub fn told(&self) -> &str {
        let mut names = self.elements.iter().map(|element| element.name.as_str());
        let told = names.find_map(|name| name.strip_prefix("told:"));
        told.unwrap_or_else(|| panic!("the app tells nothing in:\n{}", self.text))
    }

    /// Holds that the person's window in front and their keyboard stayed
    /// theirs, and lets go of the desktop.
    pub fn end(self) {
        drop(self.platform);
        let looks = self.watched.same_throughout();
        same_front(self.front);
        println!("RAN: the person's window, keyboard and pointer were theirs in {looks} looks");
    }
}
