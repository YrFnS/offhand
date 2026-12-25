//! The watch window, which shows the agent's own desktop on the person's.
//! Ignored by default; run by hand, one test at a time, with
//! `cargo test -p offhand-windows --test own_watch -- --ignored --nocapture --test-threads=1`.
//!
//! Each test makes a desktop, opens Character Map on it and nowhere else,
//! and shows the watch window in a corner of the person's screen for a few
//! seconds. That window is never activated: every test holds the person's
//! window in front and the window that has their keyboard to what they
//! were, so a person who changes windows while a test runs fails it. One
//! test lets the watch window into pictures of the display for as long as
//! it compares what it shows, and looks at no pixel outside it. None
//! presses "Copy". The element names are the English ones.

#![cfg(windows)]

mod own_desk;
mod own_watch_desk;

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::PoisonError;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::{Corner, Watch};
use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_desk::{all, desktops, find, in_front, on_the_persons_desktop, runs, wait_for};
use own_watch_desk::{
    ALONE, Own, Stranger, capturable, colours, differing, exists, own, person, pictured, same,
    told, watch_window,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SW_HIDE, SW_SHOWMINNOACTIVE, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

#[test]
#[ignore = "shows the watch window on the real desktop for two seconds"]
fn it_is_on_the_persons_desktop_never_in_front_and_in_no_list_of_windows() {
    let mut own = own();
    let (window, place, style) = own.show(&Watch::default());
    let kept = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT;
    let kept = (kept | WS_EX_TOPMOST).0;
    assert_eq!(style & kept, kept, "a style that keeps it away is missing");
    // In the bottom right corner of the main display, and inside it.
    let displays = own.platform.displays().expect("the displays are listed");
    let main = displays.iter().find(|display| display.primary);
    let main = main.expect("one display is the main one");
    let (edge, floor) = (
        main.bounds.x + main.bounds.width as i32,
        main.bounds.y + main.bounds.height as i32,
    );
    let (right, bottom) = (place.x + place.width as i32, place.y + place.height as i32);
    assert!(right <= edge && bottom <= floor, "{place:?}");
    assert!(right > edge - 200 && bottom > floor - 400, "{place:?}");
    let most = 360 * main.scale_percent / 100 + 1;
    assert!(place.width.max(place.height) <= most, "{place:?}");

    // No list of windows holds it, and it is not read.
    let (theirs, read) = on_the_persons_desktop(move || {
        let person = WindowsPlatform::new(Duration::from_secs(5));
        let mut person = person.expect("UI Automation starts");
        let theirs = person.windows().expect("the person's windows are listed");
        (theirs, person.snapshot(WindowHandle(window as u64)))
    });
    assert!(theirs.iter().all(|listed| listed.handle.0 != window as u64));
    assert_eq!(read.map_err(|error| error.code), Err(ErrorCode::Refused));
    let there = own.platform.windows();
    let there = there.expect("the desktop's windows are listed");
    assert!(there.iter().all(|listed| listed.handle.0 != window as u64));

    // The person's window in front, looked at over and over while the
    // watch window shows an app that changes.
    let front = in_front();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut looks = 0;
    while Instant::now() < deadline {
        assert_eq!(in_front(), front, "another window came to the front");
        looks += 1;
        if looks % 500 == 0 {
            own.set(&format!("offhand {looks}"));
        }
    }
    same(own.before);
    println!("RAN: the watch window {window} at {place:?}; {looks} looks, the same front");
    let before = own.before;
    drop(own);
    same(before);
}

#[test]
#[ignore = "shows the watch window on the real desktop, and lets it into pictures for a moment"]
fn it_shows_what_the_app_shows_and_no_picture_of_the_display_holds_it() {
    let mut own = own();
    let (window, place, _) = own.show(&Watch::default());
    // As it ships: the picture holds what is under the watch window. It is
    // taken once the compositor has drawn the watch window: one taken in
    // its first milliseconds holds what is under it whether or not it is
    // kept out, and proved nothing.
    sleep(Duration::from_millis(500));
    let hidden = pictured(place);
    // What tells the watch window from what is under it: an eighth of it.
    let much = (place.width * place.height / 8) as usize;
    capturable(window, WDA_NONE);
    let shown = wait_for(|| Some(pictured(place)).filter(|now| differing(now, &hidden) > much));
    let shown = shown.expect("let into pictures, the watch window is in them");
    assert!(colours(&shown) > 16, "{} colours", colours(&shown));

    // The app changes, and with no call from offhand the watch window does:
    // the text in a field, which is few pixels at this size.
    own.set("offhand shows this");
    let started = Instant::now();
    let changed = wait_for(|| Some(pictured(place)).filter(|now| differing(now, &shown) > 100));
    let changed = changed.expect("the watch window follows the app");
    let (millis, pixels) = (started.elapsed().as_millis(), differing(&changed, &shown));
    assert_eq!(watch_window().map(|seen| seen.1), Some(place), "it moved");
    capturable(window, WDA_EXCLUDEFROMCAPTURE);
    let again = wait_for(|| Some(pictured(place)).filter(|now| differing(now, &changed) > much));
    assert!(again.is_some(), "kept out of pictures again, it is in one");

    // A window that grows is laid out again at the next look.
    let root = own.platform.snapshot(own.window).expect("it is read");
    let advanced = find(&root, Role::CheckBox, "Advanced view");
    let toggle = own.platform.act(advanced.handle, &ElementAction::Toggle);
    assert_eq!(toggle, Ok(()), "among {} elements", all(&root).len());
    let moved = wait_for(|| watch_window().filter(|seen| seen.1 != place));
    let (_, larger, ..) = moved.expect("the watch window follows the larger window");
    println!(
        "RAN: kept out of a picture of the display; let in, {} colours; the app's change \
         showed in {pixels} of its pixels within {millis} ms; {place:?} became {larger:?}",
        colours(&shown)
    );
    same(own.before);
}

#[test]
#[ignore = "shows the watch window on the real desktop for four seconds"]
fn what_it_costs_the_offhand_process() {
    let mut own = own();
    let type_it = |own: &mut Own, round: u32| own.set(&format!("offhand {round}"));
    let unseen = own.cost(type_it);
    own.show(&Watch::default());
    let idle = own.cost(|_, _| {});
    let busy = own.cost(type_it);
    println!(
        "RAN: of one core, offhand used {idle:.2}% while the app shown was idle, {busy:.2}% \
         while it changed ten times a second, and {unseen:.2}% for those changes with no \
         watch window"
    );
    same(own.before);
}

#[test]
#[ignore = "shows the watch window on the real desktop for a second"]
fn it_goes_with_the_platform_and_the_settings_place_it() {
    let mut own = own();
    let first = own.show(&Watch::default()).0;
    let watch = Watch {
        corner: Corner::TopLeft,
        on_top: false,
        side_pixels: 240,
        refresh_millis: 100,
        ..Watch::default()
    };
    let (window, place, style) = own.show(&watch);
    assert!(!exists(first), "one watch window at a time");
    assert_eq!(style & WS_EX_TOPMOST.0, 0, "it is not kept on top");
    assert_eq!(style & WS_EX_NOACTIVATE.0, WS_EX_NOACTIVATE.0);
    assert!(place.x < 200 && place.y < 200, "the top left: {place:?}");
    let name = own.platform.own_desktop().expect("a desktop").to_owned();
    let apps = own.platform.apps().expect("the desktop's apps are listed");
    let pid = apps.first().expect("Character Map runs there").pid;
    sleep(Duration::from_millis(500));
    same(own.before);

    let started = Instant::now();
    let Own {
        platform, before, ..
    } = own;
    drop(platform);
    let millis = started.elapsed().as_millis();
    assert!(!exists(window), "the watch window outlived the platform");
    assert!(watch_window().is_none());
    assert!(wait_for(|| (!runs(pid)).then_some(())).is_some());
    assert!(wait_for(|| (!desktops().contains(&name)).then_some(())).is_some());
    println!("RAN: {place:?}; the watch window was gone when the drop returned, {millis} ms");
    same(before);
}

#[test]
#[ignore = "shows the watch window on the real desktop, and hides and minimises it for a second each"]
fn it_is_not_lost_to_a_program_that_closes_hides_or_minimises_it() {
    let mut own = own();
    // A second between two looks, so that a moment without it can be seen.
    let look = Duration::from_secs(1);
    let watch = Watch {
        refresh_millis: 1000,
        ..Watch::default()
    };
    let (window, place, _) = own.show(&watch);
    assert!(own.platform.shown_to_person(), "shown from the start");

    // Asked to close, as any program can ask it: it stays.
    told(window, None);
    sleep(Duration::from_millis(300));
    assert!(exists(window), "a request to close it destroyed it");
    assert!(own.platform.shown_to_person(), "after a request to close");

    let mut said = Vec::new();
    for (what, how) in [("hidden", SW_HIDE), ("minimised", SW_SHOWMINNOACTIVE)] {
        told(window, Some(how));
        // While it is gone the answer is no: asked over and over, with no
        // wait, until the look that puts it right.
        let (gone, mut seen_gone) = (Instant::now(), false);
        while !seen_gone && gone.elapsed() < look / 2 {
            seen_gone = !own.platform.shown_to_person();
        }
        assert!(seen_gone, "{what}, it was still said to be shown");
        let back = wait_for(|| own.platform.shown_to_person().then(|| gone.elapsed()));
        let back = back.unwrap_or_else(|| panic!("{what}, it never came back"));
        assert!(back <= look * 2, "{what}, back only after {back:?}");
        let now = watch_window().map(|seen| (seen.0, seen.1, seen.3));
        assert_eq!(now, Some((window, place, true)), "{what}");
        said.push(format!("{what}: back {} ms later", back.as_millis()));
        same(own.before);
    }
    println!("RAN: a request to close left it; {}", said.join("; "));
    let before = own.before;
    drop(own);
    same(before);
}

#[test]
#[ignore = "shows the watch window on the real desktop for a few seconds"]
fn a_program_offhand_did_not_start_there_is_drawn_like_any_other() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let before = person();
    let platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5));
    let mut platform = platform.expect("Windows makes a desktop and UI Automation starts");
    let shown = platform.show_own_desktop(&Watch::default());
    shown.expect("the watch window is made");
    // Nothing is open there, and nothing is drawn: the caption alone.
    let (_, empty, ..) = watch_window().expect("it is on their desktop");
    assert!(empty.height < 60, "something is drawn already: {empty:?}");

    let name = platform.own_desktop().expect("a desktop").to_owned();
    let stranger = Stranger::start(&name);
    let drawn = wait_for(|| watch_window().filter(|seen| seen.1.height > empty.height * 4));
    let (_, drawn, ..) = drawn.expect("the watch window draws the program nobody asked for");
    let apps = platform.apps().expect("the desktop's apps are listed");
    same(before);
    drop(stranger);
    let gone = wait_for(|| watch_window().filter(|seen| seen.1 == empty));
    assert!(gone.is_some(), "it is drawn after it ended");
    println!(
        "RAN: {empty:?} became {drawn:?}; offhand lists {} apps there",
        apps.len()
    );
    drop(platform);
    same(before);
}

/// Set for the second copy of this test program, which the test below starts.
const OTHER_COPY: &str = "OFFHAND_TEST_OWN_WATCH_TO_KILL";
const OTHER_HALF: &str = "the_other_copy_shows_the_watch_window_and_waits_to_be_killed";

#[test]
#[ignore = "the other copy's half of the test below; alone it does nothing"]
fn the_other_copy_shows_the_watch_window_and_waits_to_be_killed() {
    if std::env::var_os(OTHER_COPY).is_none() {
        return;
    }
    let mut own = own();
    let window = own.show(&Watch::default()).0;
    let apps = own.platform.apps().expect("the desktop's apps are listed");
    println!("MADE {window} {}", apps.first().expect("Character Map").pid);
    // Killed long before this ends.
    sleep(Duration::from_secs(60));
}

#[test]
#[ignore = "starts a second copy of this test program, which shows the watch window on the real desktop, and kills that copy"]
fn it_is_gone_when_offhand_is_killed() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let before = person();
    let this_program = std::env::current_exe().expect("a test program knows its own path");
    let mut copy = Command::new(this_program)
        .args(["--ignored", "--exact", "--nocapture", OTHER_HALF])
        .env(OTHER_COPY, "1")
        .stdout(Stdio::piped())
        .spawn()
        .expect("a test program can start a copy of itself");
    let said = BufReader::new(copy.stdout.take().expect("a piped stdout"));
    let made = said.lines().map_while(Result::ok).find_map(|line| {
        let (window, pid) = line.strip_prefix("MADE ")?.split_once(' ')?;
        Some((window.parse::<usize>().ok()?, pid.parse::<u32>().ok()?))
    });
    let Some((window, pid)) = made else {
        _ = copy.kill();
        panic!("the other copy showed no watch window");
    };
    assert!(exists(window), "the watch window is there before the kill");
    same(before);

    copy.kill().expect("the other copy is killed");
    let started = Instant::now();
    _ = copy.wait();
    let gone = wait_for(|| (!exists(window)).then_some(()));
    assert!(gone.is_some(), "the watch window outlived the process");
    println!(
        "RAN: the copy, process {}, was killed; its watch window was gone {} ms later",
        copy.id(),
        started.elapsed().as_millis()
    );
    assert!(wait_for(|| (!runs(pid)).then_some(())).is_some(), "its app");
    same(before);
}

#[test]
#[ignore = "shows the watch window on the real desktop for a few seconds, and moves it"]
fn the_person_moves_and_sizes_it_in_the_config_file_while_it_is_there() {
    let file = std::env::temp_dir().join(format!("offhand-watch-{}.toml", std::process::id()));
    let write = |text: &str| std::fs::write(&file, text).expect("the config file is written");
    write("");
    let mut own = own();
    let watch = Watch {
        refresh_millis: 100,
        file: Some(file.clone()),
        ..Watch::default()
    };
    let (window, first, _) = own.show(&watch);
    write("[watch]\ncorner = \"top-left\"\nside_pixels = 240\n");
    let moved = wait_for(|| watch_window().filter(|seen| seen.1.x < 200 && seen.1.y < 200));
    let (same_window, moved, ..) = moved.expect("it moves to the top left");
    assert_eq!(same_window, window);
    assert!(moved.width <= first.width, "{moved:?} from {first:?}");

    // It cannot be hidden from there: the agent can edit the file too.
    write("[watch]\nshow = false\non_top = false\n");
    let back = wait_for(|| watch_window().filter(|seen| seen.1 == first));
    let (_, _, style, visible) = back.expect("it goes back to its corner");
    assert!(visible && own.platform.shown_to_person());
    assert_ne!(style & WS_EX_TOPMOST.0, 0, "it is still kept on top");
    std::fs::remove_file(&file).expect("the config file is removed");
    println!("RAN: moved to {moved:?}, and back to where it was, {first:?}");
    same(own.before);
}
