//! `open` of a web address on the agent's own desktop, for real: the
//! platform starts Edge there, on a profile folder this test names, and
//! the page is read there. Ignored by default. Run the canary first (see
//! `foreground/canary.rs`), then by hand
//! `cargo test -p offhand-windows --test own_browser_open -- --ignored --nocapture`.
//!
//! It reads `https://example.com/`, a page kept for such use, and sends it
//! nothing: `open` takes no `file:` address, so no page of the test's own
//! can stand in. The profile folder is in the temporary folder and is not
//! kept, so the platform empties it when its desktop ends.
//!
//! Nothing here comes onto the person's screen, posts input or reads a
//! window of theirs: of their windows it takes the id of the process that
//! made each, to see that none is the browser's. A person who changes
//! windows while it runs fails it. It passes with Edge open on the
//! person's desktop too, which is what it was written to show: the browser
//! started here hands nothing over to that one.

#![cfg(windows)]

mod own_desk;

use std::ffi::c_void;
use std::fs;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::{Browser, MARK};
use offhand_core::perception::Role;
use offhand_core::platform::{OpenTarget, Platform, RawElement};
use offhand_windows::WindowsPlatform;
use own_desk::{all, desktops, find, in_front, on_the_persons_desktop, runs, same_front, wait_for};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId};
use windows::core::BOOL;

const ADDRESS: &str = "https://example.com/";
/// The page itself, as a snapshot reads it: the document by its title.
const HEADING: (Role, &str) = (Role::Document, "Example Domain");

/// How many top-level windows of the calling thread's desktop a process
/// among `processes` made.
fn windows_of(processes: &[u32]) -> usize {
    unsafe extern "system" fn collect(hwnd: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the pointer `windows_of` gave `EnumWindows`,
        // which calls back only on that thread and before it returns, so
        // the vector is alive and nothing else touches it.
        let found = unsafe { &mut *(found.0 as *mut Vec<usize>) };
        found.push(hwnd.0 as usize);
        true.into()
    }

    let mut found: Vec<usize> = Vec::new();
    // SAFETY: `collect` turns the parameter back into the vector it points
    // to, and the vector outlives the call.
    _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut found as isize)) };
    found.retain(|&window| {
        let mut process = 0_u32;
        // SAFETY: the pointer is to `process`, which the call fills; a
        // handle that names no window leaves it zero.
        unsafe { GetWindowThreadProcessId(HWND(window as *mut c_void), Some(&raw mut process)) };
        processes.contains(&process)
    });
    found.len()
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).map(|entries| entries.flatten().collect::<Vec<_>>());
    let names = entries.unwrap_or_default().into_iter();
    names
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

fn has(root: &RawElement, (role, name): (Role, &str)) -> bool {
    let mut elements = all(root).into_iter();
    elements.any(|element| element.role == role && element.name == name)
}

#[test]
#[ignore = "makes a desktop of its own, starts Edge on it on a profile of its own, and reads \
            example.com"]
fn open_shows_a_web_address_in_a_browser_on_the_desktop_of_its_own() {
    let front = in_front();
    let folder = format!("offhand-own-browser-open-{}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let settings = Browser {
        apps: vec!["Microsoft Edge".to_owned()],
        profile: folder.join("profile"),
        keep_profile: false,
        ..Browser::default()
    };
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let name = platform.own_desktop().expect("it has a desktop").to_owned();
    assert!(desktops().contains(&name), "{name}: {:?}", desktops());
    platform.set_own_browser(&settings);

    let started = Instant::now();
    let opened = platform.open(&OpenTarget::Address(ADDRESS.to_owned()), 10);
    opened.expect("the browser is started on the desktop of its own");
    println!(
        "TIMING: `open` returned after {} ms",
        started.elapsed().as_millis()
    );
    // Twice the ten seconds of `wait_for`: a browser's first start on a new
    // profile is slow.
    let listed = (0..2).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows();
            windows
                .expect("the desktop's windows are listed")
                .into_iter()
                .next()
        })
    });
    let window = listed.expect("the browser has a window on the desktop of its own");
    println!(
        "TIMING: listed on {name} after {} ms: {window:?}",
        started.elapsed().as_millis()
    );
    // The browser runs on the folder it was given, which offhand marked.
    let data = settings.profile.join("Local State");
    assert!(
        wait_for(|| data.exists().then_some(())).is_some(),
        "{data:?}"
    );
    assert!(settings.profile.join(MARK).exists());

    // Read until the page is there, keeping the last read.
    let patience = Instant::now() + Duration::from_secs(20);
    let (root, millis) = loop {
        let began = Instant::now();
        let root = platform.snapshot(window.handle);
        let root = root.expect("the browser's window on the desktop of its own is read");
        if has(&root, HEADING) || Instant::now() > patience {
            break (root, began.elapsed().as_secs_f64() * 1000.0);
        }
        sleep(Duration::from_millis(200));
    };
    let page = has(&root, HEADING);
    println!(
        "TIMING: snapshot of {} elements in {millis:.1} ms, {} ms after `open`; the page's \
         heading was read: {page}",
        all(&root).len(),
        started.elapsed().as_millis()
    );

    // None of the browser's windows is among the person's.
    let apps = platform.apps().expect("the desktop's apps are listed");
    let processes: Vec<u32> = apps.iter().map(|app| app.pid).collect();
    let browsers = processes.clone();
    let theirs = on_the_persons_desktop(move || windows_of(&browsers));
    println!("RAN: the desktop's apps are {apps:?}; windows of them among the person's: {theirs}");

    if page {
        let heading = find(&root, HEADING.0, HEADING.1);
        println!(
            "RAN: the heading is {:?} at {:?}",
            heading.name, heading.bounds
        );
    } else {
        // What the window held in its place, for whoever reads the failure.
        let named = all(&root).into_iter().filter(|held| !held.name.is_empty());
        let held: Vec<_> = named.map(|held| (held.role, &held.name)).collect();
        println!("RAN: the window held {held:?}");
    }

    let ending = Instant::now();
    drop(platform);
    println!(
        "TIMING: the desktop ended in {} ms",
        ending.elapsed().as_millis()
    );
    // The browser ends with the desktop.
    let ended = wait_for(|| {
        processes
            .iter()
            .all(|&process| !runs(process))
            .then_some(())
    });
    // Not kept: the folder holds its mark and nothing else once the
    // desktop has ended.
    let emptied = wait_for(|| (names(&settings.profile) == [MARK]).then_some(()));
    println!(
        "RAN: after the desktop ended the profile folder holds {:?}",
        names(&settings.profile)
    );
    _ = fs::remove_dir_all(&folder);
    assert!(page, "the page at {ADDRESS} was not read");
    assert_eq!(
        theirs, 0,
        "a window of the browser is on the person's desktop"
    );
    assert!(ended.is_some(), "the browser outlived the desktop");
    assert!(emptied.is_some(), "the profile folder was not emptied");
    same_front(front);
}

/// Reads the one window of `platform`'s desktop until the page is in it,
/// for at most twenty seconds: whether it was read, and how many windows
/// that desktop had at the last look.
fn page_in_the_one_window(platform: &mut WindowsPlatform) -> (bool, usize) {
    let patience = Instant::now() + Duration::from_secs(20);
    loop {
        let windows = platform
            .windows()
            .expect("the desktop's windows are listed");
        let read = windows
            .first()
            .map(|window| platform.snapshot(window.handle));
        let page = matches!(&read, Some(Ok(root)) if has(root, HEADING));
        if (page && windows.len() == 1) || Instant::now() > patience {
            return (page, windows.len());
        }
        sleep(Duration::from_millis(200));
    }
}

/// Ends `platform` and waits for every app of its desktop to be gone.
fn ended(mut platform: WindowsPlatform) -> bool {
    let apps = platform.apps().expect("the desktop's apps are listed");
    drop(platform);
    wait_for(|| apps.iter().all(|app| !runs(app.pid)).then_some(())).is_some()
}

#[test]
#[ignore = "makes two desktops of its own in turn, starts Edge on each on one kept profile of \
            its own, and reads example.com"]
fn a_browser_opened_by_its_name_runs_on_offhands_profile_and_is_given_the_address_after() {
    let front = in_front();
    let folder = format!("offhand-own-browser-named-{}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let settings = Browser {
        apps: vec!["Microsoft Edge".to_owned()],
        profile: folder.join("profile"),
        keep_profile: true,
        ..Browser::default()
    };
    let own = || {
        let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
            .expect("Windows makes a desktop and UI Automation starts");
        platform.set_own_browser(&settings);
        platform
    };

    // By its name first: the profile is offhand's, not the one the Start
    // menu's entry would give it.
    let mut platform = own();
    let started = Instant::now();
    let named = platform.open(&OpenTarget::App("Microsoft Edge".to_owned()), 10);
    named.expect("the browser is started by its name on the desktop of its own");
    println!(
        "TIMING: `open` by name returned after {} ms; the profile folder holds {:?}",
        started.elapsed().as_millis(),
        names(&settings.profile)
    );
    let data = settings.profile.join("Local State");
    let on_ours = wait_for(|| data.exists().then_some(())).is_some();
    let window = wait_for(|| platform.windows().ok()?.into_iter().next());
    println!("RAN: by name, the desktop has {window:?}");

    // Then an address, in the same session: the same browser takes it.
    let opened = platform.open(&OpenTarget::Address(ADDRESS.to_owned()), 10);
    opened.expect("the address is given to the browser of this desktop");
    let (page, windows) = page_in_the_one_window(&mut platform);
    println!(
        "RAN: after the address, {} ms in, the page was read: {page}; windows there: {windows}",
        started.elapsed().as_millis()
    );
    let apps = platform.apps().expect("the desktop's apps are listed");
    let browsers: Vec<u32> = apps.iter().map(|app| app.pid).collect();
    let theirs = on_the_persons_desktop(move || windows_of(&browsers));
    println!("RAN: the desktop's apps are {apps:?}; windows of them among the person's: {theirs}");
    let first_ended = ended(platform);

    // The folder was kept. A second session's browser starts on a folder
    // that holds a browser's files already, and is held to it all the same.
    let kept = names(&settings.profile);
    println!("RAN: kept between the sessions: {kept:?}");
    let mut platform = own();
    let again = platform.open(&OpenTarget::Address(ADDRESS.to_owned()), 10);
    again.expect("a browser is started on the kept folder");
    let (page_again, windows_again) = page_in_the_one_window(&mut platform);
    println!("RAN: second session, the page was read: {page_again}; windows: {windows_again}");
    let second_ended = ended(platform);

    _ = fs::remove_dir_all(&folder);
    assert!(on_ours, "the browser opened by name wrote no {data:?}");
    assert!(window.is_some(), "the browser opened by name had no window");
    assert!(page && page_again, "the page at {ADDRESS} was not read");
    assert_eq!((windows, windows_again), (1, 1), "one browser window");
    assert_eq!(
        theirs, 0,
        "a window of the browser is on the person's desktop"
    );
    assert!(kept.iter().any(|name| name == "Local State"), "{kept:?}");
    assert!(
        first_ended && second_ended,
        "a browser outlived its desktop"
    );
    same_front(front);
}
