//! A measurement, not a check: do the numbers of a window's elements stay
//! put from one read to the next while nothing changes the window (issue
//! 184)? Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_numbers -- --ignored --nocapture`.
//!
//! It makes a desktop, opens Character Map on it and nowhere else, and reads
//! that window twenty times through a background session, which acts on
//! nothing. For each read that is not as the one before it prints the
//! elements that came and went, by number, role and name. Nothing here comes
//! onto the person's screen: the person's window in front is read before and
//! after, and it must be the same one, so a person who changes windows while
//! it runs fails it.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;

use std::thread::sleep;
use std::time::Duration;

use offhand_core::config::{Actions, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role};
use offhand_core::platform::{OpenTarget, Platform, Window};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_desk::{desktops, in_front, same_front, wait_for};

const READS: usize = 20;

/// An element as two reads are compared: its number, and what it is.
type Numbered = (u32, Role, String);

/// The elements of `one` that `other` has no element of the same role and
/// name left for: of three alike against two, the last.
fn alone<'a>(one: &'a [Numbered], other: &[Numbered]) -> Vec<&'a Numbered> {
    let mut left: Vec<&Numbered> = other.iter().collect();
    let unmatched = |element: &&Numbered| {
        let alike = |other: &&Numbered| (other.1, &other.2) == (element.1, &element.2);
        let same = left.iter().position(alike);
        same.map(|at| left.swap_remove(at)).is_none()
    };
    one.iter().filter(unmatched).collect()
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn what_comes_and_goes_between_twenty_reads_of_an_unchanged_window() {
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
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let session = Session::unbound(
        Mode::Background,
        rules,
        Limits::default(),
        Actions::default(),
    );
    let session = session.on_desktop(Desktop::Own);
    let mut session = session.expect("background mode takes the desktop");
    session.bind(window).expect("the session had none");
    let mut read = || {
        let (_, snapshot) = session.observe(&mut platform).ok()?;
        let numbered = |element: &Element| (element.id, element.role, element.name.clone());
        Some(snapshot.elements().iter().map(numbered).collect())
    };
    // The window as it opens, and a moment for it to be done with that.
    let first: Option<Vec<Numbered>> = wait_for(&mut read);
    first.expect("the window is read");
    sleep(Duration::from_secs(1));
    let reads: Vec<Vec<Numbered>> = (0..READS)
        .map(|_| read().expect("the window is read"))
        .collect();

    let mut differed = 0;
    for (at, pair) in reads.windows(2).enumerate() {
        let (before, after) = (&pair[0], &pair[1]);
        if before == after {
            continue;
        }
        differed += 1;
        let (went, came) = (alone(before, after), alone(after, before));
        println!(
            "read {} is not as read {}: {} elements, then {}",
            at + 2,
            at + 1,
            before.len(),
            after.len()
        );
        for (what, elements) in [("went", &went), ("came", &came)] {
            for (number, role, name) in elements {
                println!("  {what}: #{number} {role:?} {name:?}");
            }
        }
        // The same elements under other numbers, or in another order.
        let moved = before.iter().zip(after).find(|(was, is)| was != is);
        if let (true, Some((was, is))) = (went.is_empty() && came.is_empty(), moved) {
            println!("  none came or went; the first that differs: {was:?}, then {is:?}");
        }
    }
    let sizes = reads.iter().map(Vec::len);
    println!(
        "RAN: {differed} of {READS} reads of an unchanged Character Map were not as the read \
         before; a read held {} to {} elements",
        sizes.clone().min().unwrap_or(0),
        sizes.max().unwrap_or(0)
    );
    drop(platform);
    let gone = wait_for(|| (!desktops().contains(&desktop)).then_some(()));
    assert!(gone.is_some(), "{desktop} is still in {:?}", desktops());
    same_front(front);
}
