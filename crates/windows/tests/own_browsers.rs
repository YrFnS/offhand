//! Several agents with the same settings, each with a browser on a desktop
//! of its own at the same time, and one after an agent that was killed.
//! Ignored by default; run each by hand and alone with
//! `cargo test -p offhand-windows --test own_browsers -- --ignored --exact --nocapture <name>`.
//!
//! Each agent is a copy of this test program, as each has an offhand of its
//! own. It serves itself a page on this computer alone (`own_page_site`)
//! with a title no other agent's has, opens it in Edge, reads it and presses
//! its button. All are given one profile folder, in a temporary folder that
//! is removed. Nothing here comes
//! onto the person's screen: the person's window in front must be the same
//! one before and after, so a person who changes windows while it runs fails
//! it. Edge may be open.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_page_site;

use std::fs;
use std::io::{BufRead, BufReader, Lines, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use offhand_core::config::{Browser, MARK, PROFILE_FLAG};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, OpenTarget, Platform, RawElement, Window};
use offhand_windows::WindowsPlatform;
use own_browser_edge::outlived;
use own_desk::probe::{self, step};
use own_desk::{all, in_front, same_front, wait_for};

/// Set for a copy of this test program: the title of its page, the setting
/// `browser.profile`, and whether `browser.keep_profile` is on.
const PAGE: &str = "OFFHAND_TEST_AN_AGENTS_PAGE";
const PROFILE: &str = "OFFHAND_TEST_AN_AGENTS_PROFILE";
const KEEP: &str = "OFFHAND_TEST_AN_AGENT_KEEPS_IT";
const AGENT: &str = "an_agent_opens_a_page_and_presses_its_button";
/// The titles of the agents' pages.
const PAGES: [&str; 3] = ["Apples", "Pears", "Plums"];
/// What begins the lines a copy prints: once it has its desktop, and once
/// its page has answered a press.
const READY: &str = "READY";
const DONE: &str = "DONE ";
/// How long an agent waits for a browser that is ending to let go of an
/// emptied folder, and of a kept one (`profile::EMPTIED`, `profile::KEPT`).
const EMPTIED: Duration = Duration::from_secs(5);
const KEPT: Duration = Duration::from_secs(10);

struct Agent {
    program: Child,
    said: Lines<BufReader<ChildStdout>>,
}

impl Agent {
    fn new(page: &str, profile: &Path, keep: bool) -> Self {
        let this_program = std::env::current_exe().expect("a test program knows its own path");
        let mut program = Command::new(this_program)
            .args(["--ignored", "--exact", "--nocapture", AGENT])
            .env(PAGE, page)
            .env(PROFILE, profile)
            .env(KEEP, keep.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("a test program can start a copy of itself");
        let said = program.stdout.take().expect("a piped stdout");
        let said = BufReader::new(said).lines();
        let mut agent = Self { program, said };
        step(&format!("agent {page} is process {}", agent.program.id()));
        agent.says(READY);
        step(&format!("agent {page} is ready"));
        agent
    }

    /// Lets it open its browser, or the next time press the button again.
    fn go(&mut self) {
        let mut input = self.program.stdin.as_ref().expect("a piped stdin");
        input.write_all(b"go\n").expect("the agent reads its input");
    }

    /// What follows `begin` on the next line of its that has it.
    fn says(&mut self, begin: &str) -> String {
        let mut lines = self.said.by_ref().map_while(Result::ok);
        let line = lines.find_map(|line| Some(line.split_once(begin)?.1.to_owned()));
        line.unwrap_or_else(|| panic!("the agent ended before it said {begin:?}"))
    }

    /// Ends it as a run ends, or kills it, and says how long that took.
    fn end(mut self, killed: bool) -> Duration {
        let began = Instant::now();
        if killed {
            self.program.kill().expect("the agent is killed");
        }
        drop(self.program.stdin.take());
        let ended = self.program.wait().expect("the agent ends");
        assert_eq!(ended.success(), !killed, "the agent: {ended}");
        began.elapsed()
    }
}

#[test]
#[ignore = "one agent of the tests below; alone it does nothing"]
fn an_agent_opens_a_page_and_presses_its_button() {
    let Some(profile) = std::env::var_os(PROFILE) else {
        return;
    };
    let title = std::env::var(PAGE).expect("an agent is told its page");
    let page = own_page_site::serve_titled(&title);
    step(&format!(
        "agent {title} serves {page} and makes its desktop"
    ));
    let made = WindowsPlatform::on_own_desktop(Duration::from_secs(5));
    let mut platform = made.expect("Windows makes a desktop and UI Automation starts");
    step(&format!("agent {title} is on {:?}", platform.own_desktop()));
    platform.set_own_browser(&Browser {
        apps: vec!["Microsoft Edge".to_owned()],
        profile: profile.into(),
        keep_profile: std::env::var(KEEP).is_ok_and(|keep| keep == "true"),
        ..Browser::default()
    });
    let mut input = std::io::stdin().lines();
    println!("{READY}");
    let mut expected = "keys:".to_owned();
    // The test closes this pipe when it is done, and ending does so too.
    while input.next().is_some() {
        let began = Instant::now();
        if expected == "keys:" {
            step(&format!("agent {title} opens its page"));
            let opened = platform.open(&OpenTarget::Address(page.clone()), 10);
            step(&format!("agent {title}: open said {opened:?}"));
            opened.unwrap_or_else(|error| panic!("{error}"));
        }
        let open = began.elapsed().as_millis();
        let notes = platform.notes();
        let told = notes.len();
        let button = |at: &RawElement| at.role == Role::Button && at.name == "Press me";
        // Twice, since a browser's first start on a new profile is slow.
        let found = (0..2).find_map(|_| wait_for(|| look(&mut platform, button)));
        let listed = platform.windows().map(|all| {
            let said = |window: Window| (window.app, window.title, window.bounds);
            all.into_iter().map(said).collect::<Vec<_>>()
        });
        step(&format!(
            "agent {title}: button {}, windows {listed:?}, notes {notes:?}",
            found.is_some()
        ));
        let found = found.expect("the page is there and has its button");
        let read = began.elapsed().as_millis();
        let pressed = platform.act(found.handle, &ElementAction::Press);
        step(&format!("agent {title}: the press said {pressed:?}"));
        pressed.expect("the button is pressed");
        expected.push_str(" [pressed]");
        let keys = |at: &RawElement| at.name.starts_with(&expected);
        let answer = wait_for(|| look(&mut platform, keys)).expect("the page answers the press");
        let answered = began.elapsed().as_millis();
        assert_eq!(answer.name, expected, "pressed by this agent alone");
        for other in PAGES {
            let document = |at: &RawElement| at.role == Role::Document && at.name == other;
            let shown = look(&mut platform, document).is_some();
            assert_eq!(shown, other == title, "{title} shows {other}");
        }
        println!(
            "{DONE}{title}: told {told}, open {open} ms, read {read} ms, pressed {answered} ms"
        );
    }
}

/// The first element that `is` gives in a window of the desktop.
fn look(platform: &mut WindowsPlatform, is: impl Fn(&RawElement) -> bool) -> Option<RawElement> {
    let window = platform.windows().ok()?.into_iter().next()?;
    let read = platform.snapshot(window.handle).ok()?;
    all(&read).into_iter().find(|element| is(element)).cloned()
}

/// A new temporary folder for `test`, and the names of what is in one.
fn temporary(test: &str) -> PathBuf {
    let folder = format!("offhand-own-browsers-{}-{test}", std::process::id());
    std::env::temp_dir().join(folder)
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).expect("the folder is there").flatten();
    let names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

/// Removes `folder`, once the browsers that ended there have let go of it.
fn removed(folder: &Path) {
    let removed = (0..4).find_map(|_| wait_for(|| fs::remove_dir_all(folder).ok()));
    assert!(removed.is_some(), "{} is left", folder.display());
}

/// The command lines of the browsers that run on a folder in `folder`: the
/// first process of each, which starts the others.
fn browsers(folder: &Path) -> Vec<String> {
    let script = format!(
        "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-CimInstance Win32_Process \
         -Filter \"Name='msedge.exe'\" | ForEach-Object {{ $_.CommandLine }} | Where-Object {{ $_ \
         -and $_.Contains('{}') -and -not $_.Contains('--type=') }}",
        folder.display()
    );
    let asked = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .expect("PowerShell runs");
    assert!(asked.status.success(), "the processes are listed");
    let lines = String::from_utf8_lossy(&asked.stdout);
    lines.lines().map(str::to_owned).collect()
}

/// Two, and then three on the folders those left. Each reads its own page.
/// The first ends while the others work on.
#[test]
#[ignore = "makes up to three desktops of offhand's own at a time and starts Edge on each, on new profiles"]
fn agents_with_the_same_settings_each_have_a_browser_at_the_same_time() {
    let front = in_front();
    step(&format!("start; in front: {}", probe::front()));
    let folder = temporary("at-once");
    let flags: Vec<String> = Browser::default().flags().map(str::to_owned).collect();
    for agents in [2, 3] {
        step(&format!("{agents} agents start"));
        let agent = |page| Agent::new(page, &folder.join("browser"), true);
        let mut all: Vec<Agent> = PAGES[..agents].iter().copied().map(agent).collect();
        all.iter_mut().for_each(Agent::go);
        let mut told = 0;
        for agent in &mut all {
            let done = agent.says(DONE);
            println!("TIMING: {agents} at once: {done}");
            told += usize::from(done.contains(": told 1,"));
        }
        assert_eq!(told, agents - 1, "all but the one on the kept folder");
        let taken = names(&folder);
        println!("RAN: {agents} at once on {taken:?}");
        assert_eq!(
            taken,
            ["browser", "browser-2", "browser-3"][..agents],
            "one each"
        );
        // One browser on each folder, and each held to all that one is.
        let lines = browsers(&folder);
        step(&format!("browsers on the folder: {lines:#?}"));
        assert_eq!(lines.len(), agents, "{lines:?}");
        for name in &taken {
            let on = format!("{PROFILE_FLAG}=\"{}\"", folder.join(name).display());
            let of: Vec<_> = lines.iter().filter(|line| line.contains(&on)).collect();
            assert_eq!(of.len(), 1, "{on} in {lines:?}");
            assert!(flags.iter().all(|flag| of[0].contains(flag)), "{of:?}");
            assert!(!of[0].contains("remote-debugging"), "{of:?}");
            let holds = names(&folder.join(name));
            assert!(holds.iter().any(|held| held == "Local State"), "{holds:?}");
        }
        // One that ends takes no other browser with it.
        let mut ends = vec![all.remove(0).end(false)];
        step(&format!("the first agent ended in {ends:?}"));
        let ended = wait_for(|| (browsers(&folder).len() == agents - 1).then_some(()));
        assert!(ended.is_some(), "its own browser ended and no other");
        for agent in &mut all {
            agent.go();
            println!("TIMING: after one ended: {}", agent.says(DONE));
        }
        ends.extend(all.into_iter().map(|agent| agent.end(false)));
        step(&format!("all agents ended in {ends:?}"));
        let gone = wait_for(|| browsers(&folder).is_empty().then_some(()));
        assert!(gone.is_some(), "a browser is left");
        // The first folder is kept, and a spare is emptied as its session
        // ends. One whose browser has files open for longer than it waits
        // leaves them to the next session.
        let kept = names(&folder.join("browser"));
        assert!(kept.iter().any(|held| held == "Local State"), "{kept:?}");
        let late = ends.iter().filter(|took| **took >= EMPTIED).count();
        let left = taken[1..].iter().map(|name| names(&folder.join(name)));
        let left: Vec<_> = left.filter(|holds| *holds != [MARK]).collect();
        println!("RAN: ended in {ends:?}, not emptied: {left:?}");
        assert!(left.len() <= late, "each that was in time emptied its own");
    }
    step(&format!("outlived: {:?}", outlived(&folder)));
    assert_eq!(outlived(&folder), Some(0), "no process of theirs is left");
    removed(&folder);
    step(&format!("end; in front: {}", probe::front()));
    same_front(front);
}

#[test]
#[ignore = "makes two desktops of offhand's own in turn, starts Edge on both, and kills the first agent"]
fn the_agent_after_one_that_was_killed_has_its_folder_or_the_next_and_no_error() {
    let front = in_front();
    for keep in [false, true] {
        let folder = temporary(if keep { "kept" } else { "emptied" });
        let profile = folder.join("browser");
        let left = profile.join("left-behind");
        let mut first = Agent::new(PAGES[0], &profile, keep);
        // The next is there already, so that it asks right after the kill.
        let mut next = Agent::new(PAGES[1], &profile, keep);
        first.go();
        let took = first.says(DONE);
        fs::write(&left, "").expect("a file is written");
        first.end(true);
        let began = Instant::now();
        next.go();
        let done = next.says(DONE);
        let taken = names(&folder);
        println!("TIMING: kept {keep}: first {took}; after the kill {done}, on {taken:?}");
        // Windows can be longer in ending a browser than an agent waits: then
        // it has the next folder, and never an error.
        if taken == ["browser"] {
            assert_eq!(left.exists(), keep, "what the first left");
        } else {
            assert_eq!(taken, ["browser", "browser-2"]);
            let waits = if keep { KEPT } else { EMPTIED };
            assert!(began.elapsed() >= waits, "it waited for the first folder");
        }
        next.end(false);
        removed(&folder);
    }
    same_front(front);
}
