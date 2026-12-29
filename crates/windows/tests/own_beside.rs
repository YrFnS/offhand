//! Two agents on one computer, each on a desktop of offhand's own, with the
//! same apps open at once: a classic app, a packaged desktop app, and a
//! browser. Ignored by default; run each by hand and alone with
//! `cargo test -p offhand-windows --test own_beside -- --ignored --exact --nocapture <name>`.
//!
//! The second agent is a second copy of this test program, as each agent has
//! an offhand of its own. Both open Character Map and Paint, which Windows
//! ships as a package, and one is refused Calculator, a Store app. In the
//! other test both open Edge with the same settings: the second gets a
//! profile folder of its own beside the first one's, in a temporary folder
//! that is removed. Edge shows its own first page there.
//! Nothing here comes onto the person's screen: the person's window in front
//! must be the same one before and after, so a person who changes windows
//! while it runs fails it. The names are the English ones.
//!
//! The first test looks at the person's windows before it starts anything,
//! and fails there when a Character Map or a Paint is among them. Edge may
//! be open.

#![cfg(windows)]

mod own_desk;

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use offhand_core::config::{Browser, OwnDesktop};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{App, ElementAction, OpenTarget, Platform, Window};
use offhand_windows::WindowsPlatform;
use own_desk::{desktops, find, in_front, on_the_persons_desktop, runs, same_front, wait_for};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::Packaging::Appx::GetPackageFullName;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::PWSTR;

/// Set for the second copy of this test program: what it opens, each as
/// `open` is given it and as its window's app is listed.
const OTHER_AGENT: &str = "OFFHAND_TEST_THE_OTHER_AGENT";
/// The profile folder of its browser.
const OTHER_PROFILE: &str = "OFFHAND_TEST_THE_OTHER_AGENTS_PROFILE";
const OTHER_HALF: &str = "the_other_agent_opens_its_apps_until_its_input_ends";
/// Begins the line the other copy prints once they are open: its desktop,
/// then the process of each.
const MADE: &str = "MADE ";
/// The text field of Character Map.
const FIELD: &str = "Characters to copy :";

/// An agent: a platform on a desktop of its own, with the settings a run
/// without a config file has.
struct Agent(WindowsPlatform);

impl Agent {
    fn new(profile: PathBuf) -> Self {
        let made = WindowsPlatform::on_own_desktop(Duration::from_secs(5));
        let mut made = made.expect("Windows makes a desktop and UI Automation starts");
        made.set_own_packaged(&OwnDesktop::default());
        made.set_own_browser(&Browser {
            profile,
            keep_profile: false,
            ..Browser::default()
        });
        Self(made)
    }

    fn desktop(&self) -> String {
        self.0.own_desktop().expect("it has a desktop").to_owned()
    }

    fn open(&mut self, name: &str) -> Result<(), Error> {
        let began = Instant::now();
        let opened = self.0.open(&OpenTarget::App(name.to_owned()), 10);
        println!("TIMING: open {name:?}: {} ms", began.elapsed().as_millis());
        opened
    }

    /// The window of `app` on this desktop, and the process that made it.
    fn window(&mut self, app: &str) -> (Window, u32) {
        let mut look = || {
            let windows = self.0.windows().expect("its windows are listed");
            let mut windows = windows.into_iter();
            windows.find(|window| window.app.eq_ignore_ascii_case(app))
        };
        // Twice, since a browser's first start on a new profile is slow.
        let found = wait_for(&mut look).or_else(|| wait_for(&mut look));
        let window = found.unwrap_or_else(|| panic!("{app} has a window there"));
        let apps = self.0.apps().expect("its apps are listed");
        let mut pids = apps.iter().filter(|listed| listed.name == window.app);
        let pid = pids.next().expect("the window's app is listed").pid;
        assert!(pids.next().is_none(), "one {app} is on this desktop");
        (window, pid)
    }

    /// The text in Character Map's field.
    fn text(&mut self, map: &Window) -> String {
        let read = self.0.snapshot(map.handle).expect("the window is read");
        let field = find(&read, Role::TextField, FIELD);
        field.value.unwrap_or_default().trim_end().to_owned()
    }
}

/// The apps that have a window on the person's desktop.
fn the_persons_apps() -> Vec<App> {
    let apps = on_the_persons_desktop(|| {
        let person = WindowsPlatform::new(Duration::from_secs(5));
        let mut person = person.expect("UI Automation starts");
        person.apps().expect("the person's apps are listed")
    });
    assert!(!apps.is_empty(), "the person's desktop has windows");
    apps
}

/// The full name of the package the process `pid` is of.
fn package(pid: u32) -> String {
    let mut name = [0_u16; 256];
    let mut units = name.len() as u32;
    // SAFETY: the call that opens takes no pointer and its handle is closed
    // once; the other writes at most `units` units into `name`, which holds
    // that many.
    let said = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
        let process = process.expect("the app's process is opened");
        let into = Some(PWSTR(name.as_mut_ptr()));
        let said = GetPackageFullName(process, &raw mut units, into);
        _ = CloseHandle(process);
        said
    };
    assert!(said.is_ok(), "process {pid} is of a package: {said:?}");
    String::from_utf16_lossy(&name[..units as usize - 1])
}

/// The second agent, with its apps open until `end`.
struct Other {
    program: Child,
    desktop: String,
    pids: Vec<u32>,
}

impl Other {
    fn with(apps: &str, profile: &Path) -> Self {
        let this_program = std::env::current_exe().expect("a test program knows its own path");
        let mut program = Command::new(this_program)
            .args(["--ignored", "--exact", "--nocapture", OTHER_HALF])
            .env(OTHER_AGENT, apps)
            .env(OTHER_PROFILE, profile)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("a test program can start a copy of itself");
        let said = BufReader::new(program.stdout.as_mut().expect("a piped stdout")).lines();
        let made = said.map_while(Result::ok).find_map(|line| {
            let mut words = line.strip_prefix(MADE)?.split(' ').map(str::to_owned);
            let desktop = words.next()?;
            Some((desktop, words.filter_map(|pid| pid.parse().ok()).collect()))
        });
        let (desktop, pids) = made.expect("the other agent opened its apps");
        Self {
            program,
            desktop,
            pids,
        }
    }

    fn runs(&self) -> bool {
        desktops().contains(&self.desktop) && self.pids.iter().all(|&pid| runs(pid))
    }

    /// Ends it, and its apps with it.
    fn end(mut self) {
        // It printed all it prints before its input ends but one line, which
        // the pipe has room for.
        drop(self.program.stdin.take());
        let ended = self.program.wait().expect("the other agent ends");
        assert!(ended.success(), "the other agent's half: {ended}");
        gone(&self.pids, &self.desktop);
    }
}

/// Holds the apps `pids` and the desktop of an agent that ended to be gone.
/// Asked for 40 s: Windows listed an Edge that had ended for 25 s, on a
/// computer at its limit.
fn gone(pids: &[u32], desktop: &String) {
    for &pid in pids {
        let gone = (0..4).find_map(|_| wait_for(|| (!runs(pid)).then_some(())));
        assert!(gone.is_some(), "process {pid} outlived its agent");
    }
    let gone = (0..4).find_map(|_| wait_for(|| (!desktops().contains(desktop)).then_some(())));
    assert!(gone.is_some(), "{desktop} is still in {:?}", desktops());
}

#[test]
#[ignore = "the other agent's half of the tests below; alone it does nothing"]
fn the_other_agent_opens_its_apps_until_its_input_ends() {
    let Ok(apps) = std::env::var(OTHER_AGENT) else {
        return;
    };
    let profile = std::env::var_os(OTHER_PROFILE).expect("it is given a profile folder");
    let mut agent = Agent::new(profile.into());
    let mut made = format!("{MADE}{}", agent.desktop());
    let mut map = None;
    for (name, app) in apps.split(';').filter_map(|both| both.split_once('=')) {
        agent.open(name).unwrap_or_else(|error| panic!("{error}"));
        let (window, pid) = agent.window(app);
        made.push_str(&format!(" {pid}"));
        map = map.or((app == "charmap").then_some(window));
    }
    println!("{made}");
    // The test closes this pipe when it is done, and ending does so too.
    _ = std::io::stdin().read(&mut [0]);
    if let Some(map) = map {
        assert_eq!(agent.text(&map), "", "nothing was written on this desktop");
    }
}

#[test]
#[ignore = "makes two desktops of offhand's own, one of them in a second copy of this program, and starts Character Map and Paint on both"]
fn two_agents_have_the_same_classic_and_the_same_packaged_app_open() {
    let front = in_front();
    for app in the_persons_apps() {
        let ours = ["charmap", "mspaint"].contains(&app.name.to_lowercase().as_str());
        assert!(!ours, "the person has {app:?} open, so nothing was started");
    }
    let no_profile = std::env::temp_dir().join("offhand-no-browser-is-opened-here");
    let other = Other::with("Character Map=charmap;mspaint=mspaint", &no_profile);

    // The same classic app, while the other agent has it open.
    let mut agent = Agent::new(no_profile);
    let desktop = agent.desktop();
    assert_eq!(agent.open("Character Map"), Ok(()), "{:?}", other.pids);
    let (map, mapping) = agent.window("charmap");
    let read = agent.0.snapshot(map.handle).expect("the window is read");
    let field = find(&read, Role::TextField, FIELD);
    let ours_only = ElementAction::SetValue("ours".to_owned());
    let set = agent.0.act(field.handle, &ours_only);
    assert_eq!(set, Ok(()));
    assert_eq!(agent.text(&map), "ours");

    // The same packaged one, by its program's file name, once the setting
    // names its package.
    let none = OwnDesktop {
        packaged_apps: Vec::new(),
        ..OwnDesktop::default()
    };
    agent.0.set_own_packaged(&none);
    let refused = agent.open("mspaint").expect_err("no setting names it");
    println!("RAN: {}", refused.message);
    assert_eq!(refused.code, ErrorCode::Refused);
    for part in ["own_desktop.packaged_apps", "`Microsoft.Paint`"] {
        assert!(refused.message.contains(part), "{part}: {refused}");
    }
    agent.0.set_own_packaged(&OwnDesktop::default());
    assert_eq!(agent.open("mspaint"), Ok(()), "{:?}", other.pids);
    let (paint, painting) = agent.window("mspaint");
    let of = package(painting);
    println!("RAN: {:?} is process {painting} of {of}", paint.title);
    assert!(paint.title.contains("Paint"), "{paint:?}");
    assert!(of.starts_with("Microsoft.Paint_"), "{of}");

    // A Store app is refused, and says why.
    let refused = agent.open("Calculator").expect_err("a Store app");
    println!("RAN: {}", refused.message);
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let why = "its entry point is not that of an ordinary desktop program";
    assert!(refused.message.contains(why), "{refused}");

    let ours = [mapping, painting];
    beside(other, agent, &ours, &desktop);
    same_front(front);
}

#[test]
#[ignore = "makes two desktops of offhand's own, one of them in a second copy of this program, and starts Edge on both, each on a new profile"]
fn two_agents_with_the_same_settings_each_have_a_browser_open() {
    let front = in_front();
    let folder = format!("offhand-own-beside-{}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let other = Other::with("Microsoft Edge=msedge", &folder.join("browser"));
    let mut agent = Agent::new(folder.join("browser"));
    let desktop = agent.desktop();
    let opened = agent.open("Microsoft Edge");
    assert_eq!(opened, Ok(()), "{:?}", other.pids);
    let (window, browsing) = agent.window("msedge");
    println!("RAN: {:?} is process {browsing}", window.title);
    // A browser writes this file a moment after its first window is there.
    for name in ["browser", "browser-2"] {
        let state = folder.join(name).join("Local State");
        assert!(
            wait_for(|| state.exists().then_some(())).is_some(),
            "{name}"
        );
    }
    beside(other, agent, &[browsing], &desktop);
    _ = std::fs::remove_dir_all(&folder);
    same_front(front);
}

/// Holds both agents to have apps of their own, none on the person's
/// desktop, and each to end its own and no other's.
fn beside(other: Other, agent: Agent, ours: &[u32], desktop: &String) {
    println!(
        "RAN: {:?} on {} and {ours:?} on {desktop}",
        other.pids, other.desktop
    );
    assert_eq!(other.pids.len(), ours.len());
    assert!(ours.iter().all(|pid| !other.pids.contains(pid)));
    assert!(other.runs(), "the other agent's apps run on");
    let shown = the_persons_apps();
    let on_theirs = |app: &&App| ours.contains(&app.pid) || other.pids.contains(&app.pid);
    assert_eq!(
        shown.iter().find(on_theirs),
        None,
        "on the person's desktop"
    );

    other.end();
    assert!(ours.iter().all(|&pid| runs(pid)), "ours run on");
    drop(agent);
    gone(ours, desktop);
}
