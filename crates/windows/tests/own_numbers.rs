//! A measurement, not a check: do the numbers of a window's elements stay
//! put from one read to the next while nothing changes the window (issue
//! 184)? Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_numbers -- --ignored --nocapture`.
//!
//! Each test makes a desktop, opens one kind of window on it and nowhere
//! else, and reads that window twenty times in about ten seconds, acting on
//! nothing: Character Map, which is of Win32, a window of Windows Forms and
//! one of WPF that Windows PowerShell makes, and a page in Edge. Each prints
//! one line that starts with `RAN:` and names every element that was in some
//! reads and not in others, or under another number: what it is, what it is
//! in, and in how many of the reads it was there. Nothing here comes onto
//! the person's screen: the person's window in front is read before and
//! after, and it must be the same one, so a person who changes windows while
//! it runs fails it.
//!
//! shortcut: Windows Forms and WPF on .NET (PowerShell 7) and the other
//! browsers are not read; add them when one of these four shows a flicker.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;
mod own_page_file;
mod own_wpf;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::{Element, Snapshot};
use offhand_core::platform::{OpenTarget, Platform, Window, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{desktops, in_front, same_front, wait_for};

/// How often a window is read, and the rest after each read.
const READS: usize = 20;
const REST: Duration = Duration::from_millis(500);

/// Nothing in it changes by itself, and no name in it matches a risk rule.
const PAGE: &str = r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand numbers</title></head>
<body>
  <h1>Fruit</h1>
  <p><input aria-label="Name"> <button>Count</button></p>
  <ul><li>Apples</li><li>Pears</li><li>Plums</li></ul>
  <p>the end</p>
</body>
</html>
"#;

/// An element as a read lists it: its number, its depth, its role and its
/// name.
type Listed = (u32, u32, String, String);

fn listed(snapshot: &Snapshot) -> Vec<Listed> {
    let one = |e: &Element| (e.id, e.depth, format!("{:?}", e.role), e.name.clone());
    snapshot.elements().iter().map(one).collect()
}

/// What `#number` of `read` is in: the last one before it that is less deep.
fn within(read: &[Listed], number: u32) -> String {
    let at = read.iter().position(|one| one.0 == number);
    let around = at.and_then(|at| read[..at].iter().rfind(|one| one.1 < read[at].1));
    around.map_or_else(
        || "no other".to_owned(),
        |(_, _, role, name)| format!("{role} {name:?}"),
    )
}

/// What `reads` of one window say of its numbers: how many elements a read
/// held, and each role and name whose elements were not under the same
/// numbers in every read. One that `came or went` was not as often in every
/// read; one `under another number` was, and so only moved for another.
///
/// shortcut: elements of one role and name are counted and not told apart
/// (what the OS tells them by is not public in core), so two of them that
/// change places are not seen; tell them apart once a line names such twins.
///
/// shortcut: a snapshot holds neither the class nor the framework of an
/// element, so a line says what the element is in, and its test what the
/// window is made with; read both from UI Automation here once a line names
/// an element that this does not identify.
fn told(reads: &[Vec<Listed>]) -> String {
    // The numbers of the elements of one role and name, read by read.
    let mut alike: BTreeMap<(&str, &str), Vec<Vec<u32>>> = BTreeMap::new();
    for (at, read) in reads.iter().enumerate() {
        for (number, _, role, name) in read {
            let numbers = alike.entry((role, name));
            numbers.or_insert_with(|| vec![Vec::new(); reads.len()])[at].push(*number);
        }
    }
    let (mut came, mut moved, mut said) = (0, 0, String::new());
    for ((role, name), numbers) in &alike {
        if numbers.windows(2).all(|pair| pair[0] == pair[1]) {
            continue;
        }
        let there = numbers.iter().filter(|read| !read.is_empty()).count();
        let least = numbers.iter().map(Vec::len).min().unwrap_or(0);
        let (most, fullest) = (0..reads.len()).fold((0, 0), |most, at| {
            let here = (numbers[at].len(), at);
            if here.0 > most.0 { here } else { most }
        });
        let around = within(&reads[fullest], numbers[fullest][0]);
        let mut under: Vec<u32> = numbers.iter().flatten().copied().collect();
        under.sort_unstable();
        under.dedup();
        let what = if least == most {
            moved += 1;
            "under another number"
        } else {
            came += 1;
            "came or went"
        };
        let all = reads.len();
        _ = write!(
            said,
            "; {what}: {role} {name:?} in {around}, there in {there} of {all} reads, {least} to \
             {most} alike, as {under:?}"
        );
    }
    let sizes = reads.iter().map(Vec::len);
    format!(
        "{} reads, {} to {} elements, {came} came or went, {moved} under another number{said}",
        reads.len(),
        sizes.clone().min().unwrap_or(0),
        sizes.max().unwrap_or(0)
    )
}

/// Reads `window`, which is `made` with what that says, `READS` times while
/// nothing changes it, and prints what the reads say of its numbers.
///
/// It holds only that every read succeeds. What comes and goes is printed
/// and held to nothing in this first version: which element it is, if any,
/// is what the run is to tell (issue 184).
fn at_rest(made: &str, platform: &mut WindowsPlatform, window: WindowHandle) {
    // The window as it opens, and a moment for it to be done with that.
    let first = wait_for(|| Snapshot::read(&mut *platform, window).ok());
    println!(
        "{made}: it was read once it had opened: {}",
        first.is_some()
    );
    sleep(Duration::from_secs(1));
    let (began, mut reads) = (Instant::now(), Vec::new());
    for read in 1..=READS {
        match Snapshot::read(&mut *platform, window) {
            Ok(snapshot) => reads.push(listed(&snapshot)),
            Err(error) => println!("{made}: read {read} failed: {error:?}"),
        }
        sleep(REST);
    }
    println!("RAN: {made}: {} in {:.1?}", told(&reads), began.elapsed());
    assert_eq!(reads.len(), READS, "a read of the window at rest failed");
}

#[test]
fn the_line_names_what_came_and_what_that_moved() {
    let one = |number, depth, role: &str, name: &str| -> Listed {
        (number, depth, role.to_owned(), name.to_owned())
    };
    let top = one(1, 0, "Window", "stand-in");
    let with = vec![
        top.clone(),
        one(2, 1, "Text", "Wait"),
        one(3, 1, "Button", "Count"),
    ];
    let without = vec![top, one(2, 1, "Button", "Count")];
    assert_eq!(
        told(&[with.clone(), with.clone()]),
        "2 reads, 3 to 3 elements, 0 came or went, 0 under another number"
    );
    assert_eq!(
        told(&[with.clone(), without, with]),
        "3 reads, 2 to 3 elements, 1 came or went, 1 under another number; under another \
         number: Button \"Count\" in Window \"stand-in\", there in 3 of 3 reads, 1 to 1 alike, \
         as [2, 3]; came or went: Text \"Wait\" in Window \"stand-in\", there in 2 of 3 reads, 0 \
         to 1 alike, as [2]"
    );
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn what_comes_and_goes_between_twenty_reads_of_an_unchanged_character_map() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let character_map = OpenTarget::App("Character Map".to_owned());
    let opened = platform.open(&character_map, 10);
    opened.expect("Character Map opens on the desktop of its own");
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("charmap");
    let listed = wait_for(|| platform.windows().ok()?.into_iter().find(is_it));
    let window = listed.expect("Character Map has a window there").handle;
    at_rest("Win32, Character Map", &mut platform, window);
    drop(platform);
    let gone = wait_for(|| (!desktops().contains(&desktop)).then_some(()));
    assert!(gone.is_some(), "{desktop} is still in {:?}", desktops());
    same_front(front);
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn what_comes_and_goes_between_twenty_reads_of_an_unchanged_windows_forms_window() {
    let front = in_front();
    let mut form = own_forms::Form::start(true, "lists");
    let made = "Windows Forms on .NET Framework, drop-down lists";
    at_rest(made, &mut form.platform, form.window);
    drop(form);
    same_front(front);
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn what_comes_and_goes_between_twenty_reads_of_an_unchanged_wpf_window() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, own_wpf::FIELDS);
    at_rest("WPF on .NET Framework, text fields", &mut platform, window);
    drop(job);
    same_front(front);
}

#[test]
#[ignore = "makes a desktop of its own and starts Edge on it"]
fn what_comes_and_goes_between_twenty_reads_of_an_unchanged_page_in_edge() {
    // It ends Edge and holds the person's window in front to what it was.
    own_page_file::shown(PAGE, "offhand numbers", |mut platform, window| {
        at_rest("a page in Edge", &mut platform, window);
    });
}
