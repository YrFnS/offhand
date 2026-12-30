//! `open` of a web address, the two tests of `open.rs` for it (issue 214):
//! a measurement each, which says which browser showed the page, whether
//! the window read back holds it, and how long that took.
//!
//! The address is of a page this test serves to this computer alone
//! (`own_page_site`), under a title no other page has. Nothing leaves the
//! computer, and no input is posted.
//!
//! On the agent's own desktop the browser is the first that is installed of
//! the default settings' own, on a profile in the temporary folder that is
//! not kept; it ends with that desktop, and nothing comes onto the person's
//! screen.
//!
//! On the person's desktop the address goes to the person's own browser, on
//! their own profile, as it does for them. The test knows the window by the
//! page's title in its own, or by a read of a window that came with the
//! call: a browser can show a page of its own first, with the page asked for
//! in a tab behind it, and the test then says what the read had. A window
//! that was not there before the call is asked to close, as the folder's is.
//! Where the page came as a tab of a window that was open already, that
//! window is left as it is, with the tab in it, and the test says so. Where
//! no window had the page, the windows that came after the call, of
//! processes made after it, are named with what a read of them had and
//! asked to close: on GitHub's runner that is the browser this call started.
//! At a desk it is also any other app that started in those twenty seconds,
//! so leave the computer alone meanwhile.
//!
//! A browser that this call started is then ended (`started`), so that the
//! tests after this one find the desktop as this one found it: a browser
//! may ask before it closes a window, and may go on running with none. A
//! browser that ran before the call is not ended.

use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::Browser;
use offhand_core::perception::Role;
use offhand_core::platform::{OpenTarget, Platform, Window, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{IsWindow, PostMessageW, WM_CLOSE};

use super::own_desk::{all, in_front};
use super::own_page_site::{ASKED, serve_titled};
use super::{NAMES, PATIENCE, Process, maker, now, says_who_has_the_keyboard, started, wait_for};

/// Serves a page for the test of `desktop`, and gives its address and its
/// title.
fn page(desktop: &str) -> (String, String) {
    let title = format!("offhand open {desktop} {}", std::process::id());
    (serve_titled(&title), title)
}

/// How many times the sites of this process were asked for anything.
fn asked() -> usize {
    ASKED.load(Ordering::Relaxed)
}

/// What one read of a window has of pages: the names of its documents, which
/// are the pages it shows, the names of its tabs, and how many elements.
#[derive(Debug)]
struct Pages {
    documents: Vec<String>,
    tabs: Vec<String>,
    elements: usize,
}

impl Pages {
    fn of(platform: &mut WindowsPlatform, window: WindowHandle) -> Self {
        let read = platform.snapshot(window).ok();
        let elements = read.as_ref().map(all).unwrap_or_default();
        let named = |role: Role| -> Vec<String> {
            let of_it = elements.iter().filter(|at| at.role == role);
            of_it.map(|at| at.name.clone()).collect()
        };
        Self {
            documents: named(Role::Document),
            tabs: named(Role::Tab),
            elements: elements.len(),
        }
    }

    /// Whether the page called `title` is one the window shows.
    fn shows(&self, title: &str) -> bool {
        self.documents.iter().any(|name| name == title)
    }

    /// Whether the window shows the page called `title` or has a tab of it.
    /// A browser can add to the name of a tab, so the title is looked for
    /// in it.
    fn has(&self, title: &str) -> bool {
        self.shows(title) || self.tabs.iter().any(|name| name.contains(title))
    }
}

/// Reads `window` until it shows the page called `title`, for twenty seconds
/// at most: whether it does, and the last read.
fn holds(platform: &mut WindowsPlatform, window: WindowHandle, title: &str) -> (bool, Pages) {
    let patience = Instant::now() + Duration::from_secs(20);
    loop {
        let read = Pages::of(platform, window);
        let page = read.shows(title);
        if page || Instant::now() > patience {
            return (page, read);
        }
        sleep(Duration::from_millis(200));
    }
}

/// A folder of the test's, removed when the test ends, however it ends.
struct Removed(PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        // A browser that is ending holds its files a moment longer.
        let gone = || fs::remove_dir_all(&self.0).is_ok() || !self.0.exists();
        _ = wait_for(|| gone().then_some(()));
    }
}

#[test]
#[ignore = "makes a desktop of its own, starts a browser there on a profile of its own, and shows \
            it a page this test serves"]
fn an_address_opens_in_a_browser_on_the_agents_own_desktop() {
    let front = in_front();
    let ((address, title), before) = (page("own"), asked());
    let name = format!("offhand-open-address-{}", std::process::id());
    // Before the platform, so that it is removed after the desktop ended.
    let folder = Removed(std::env::temp_dir().join(name));
    let settings = Browser {
        profile: folder.0.join("profile"),
        keep_profile: false,
        ..Browser::default()
    };
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    platform.set_own_browser(&settings);

    let opening = Instant::now();
    let opened = platform.open(&OpenTarget::Address(address), NAMES);
    let returned = opening.elapsed().as_millis();
    opened.expect("a browser of the default settings starts on the desktop of its own");
    // Twice: a browser's first start on a new profile is slow.
    let first = |platform: &mut WindowsPlatform| platform.windows().ok()?.into_iter().next();
    let Some(window) = (0..2).find_map(|_| wait_for(|| first(&mut platform))) else {
        println!(
            "NOT VERIFIED: `open` of an http address on the agent's own desktop returned after \
             {returned} ms, and that desktop listed no window in 20 s; this test's site was asked \
             {} times",
            asked() - before
        );
        return;
    };
    let listed = opening.elapsed().as_millis();
    let (page, Pages { elements, .. }) = holds(&mut platform, window.handle, &title);
    println!(
        "{}: `open` of an http address this test serves, on the agent's own desktop, returned \
         after {returned} ms; shown by {}, whose window was listed {listed} ms after the call; \
         the window read back holds the page: {page}, {} ms after the call, among {elements} \
         elements; this test's site was asked {} times; the person's window in front is the one \
         before: {}",
        if page { "RAN" } else { "NOT VERIFIED" },
        window.app,
        opening.elapsed().as_millis(),
        asked() - before,
        in_front() == front
    );
}

/// What this test's `open` brought, tidied when the test ends, however it
/// ends: the windows named here are asked to close, and then what the call
/// started that still runs is ended (`started`).
struct Brought {
    windows: Vec<WindowHandle>,
    address: String,
    /// Just before the call.
    called: u64,
}

impl Drop for Brought {
    fn drop(&mut self) {
        let handle = |window: &WindowHandle| HWND(window.0 as usize as *mut c_void);
        for window in &self.windows {
            // SAFETY: the call takes no pointer, and a handle that names no
            // window makes it fail.
            _ = unsafe { PostMessageW(Some(handle(window)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        // SAFETY: the call takes a handle by value.
        let there = |window: &&WindowHandle| unsafe { IsWindow(Some(handle(window))) }.as_bool();
        let left = || self.windows.iter().filter(there).count();
        // A browser that closes its window is given the time to do so itself.
        let closed = wait_for(|| (left() == 0).then_some(())).is_some();
        let Some(ran) = started::of(&self.address, self.called) else {
            println!(
                "NOT VERIFIED: Windows listed no processes, so what this `open` started was not \
                 looked for and is not ended; of the {} windows asked to close, {} are still there",
                self.windows.len(),
                left()
            );
            return;
        };
        let gone = started::end(&ran);
        println!(
            "{}: of the {} windows that this `open` brought and that were asked to close, all \
             were gone within {} s: {closed}; {} processes that the call started ran after that \
             and were ended, and all are gone: {gone}; windows still there: {}",
            if gone && left() == 0 {
                "RAN"
            } else {
                "NOT VERIFIED"
            },
            self.windows.len(),
            PATIENCE.as_secs(),
            ran.len(),
            left()
        );
    }
}

#[test]
#[ignore = "shows a page this test serves in the person's own browser on the real desktop, and \
            ends that browser where this call started it"]
fn an_address_opens_in_the_persons_own_browser() {
    let ((address, title), asked_before) = (page("person"), asked());
    let mut platform =
        WindowsPlatform::new(Duration::from_secs(5)).expect("UI Automation starts on a desktop");
    let listed = |platform: &mut WindowsPlatform| {
        let windows = platform.windows();
        windows.expect("the open windows are listed")
    };
    let before: Vec<WindowHandle> = listed(&mut platform).iter().map(|w| w.handle).collect();
    // Before anything is opened. Until the call it finds nothing to tidy.
    let mut brought = Brought {
        windows: Vec::new(),
        address: address.clone(),
        called: now(),
    };
    let called = brought.called;

    let opening = Instant::now();
    let opened = platform.open(&OpenTarget::Address(address), NAMES);
    let returned = opening.elapsed().as_millis();
    // After an error too a browser may still come, so it is looked for.
    let said = opened.map_or_else(
        |error| format!("stopped with {}: {error}", error.code.as_str()),
        |()| "returned".to_owned(),
    );
    // A window that came with the call: not there before, of a process made
    // after it.
    let came = |window: &Window| {
        let made = Process::held(maker(window.handle)).and_then(|process| process.made());
        !before.contains(&window.handle) && made.is_some_and(|at| at >= called)
    };
    // A browser puts the title of the page it shows into its window's. One
    // that shows a page of its own first has the page asked for in a tab
    // behind it, and no word of it in the window's title: so the windows
    // that came with the call are read as well.
    let look = |platform: &mut WindowsPlatform| {
        let mut windows = listed(platform);
        if let Some(at) = windows.iter().position(|w| w.title.contains(&title)) {
            return Some((windows.swap_remove(at), None));
        }
        windows.into_iter().filter(&came).find_map(|window| {
            let read = Pages::of(platform, window.handle);
            read.has(&title).then_some((window, Some(read)))
        })
    };
    // Twice: a browser's first start is slow.
    let found = (0..2).find_map(|_| wait_for(|| look(&mut platform)));
    let found_after = opening.elapsed().as_millis();
    let asked = asked() - asked_before;

    let Some((window, read)) = found else {
        let new: Vec<Window> = listed(&mut platform).into_iter().filter(&came).collect();
        brought.windows = new.iter().map(|window| window.handle).collect();
        let read: Vec<(String, String, Pages)> = {
            let read = |window: Window| {
                let pages = Pages::of(&mut platform, window.handle);
                (window.app, window.title, pages)
            };
            new.into_iter().map(read).collect()
        };
        println!(
            "NOT VERIFIED: `open` of an http address this test serves, on the person's desktop, \
             {said} after {returned} ms, and in 20 s no window had the page's title in its own \
             and none that came with the call read back a page or a tab of that title; this \
             test's site was asked {asked} times; the windows that came with the call, which \
             are asked to close, by app, title and what a read of each has: {read:?}"
        );
        return;
    };
    let own = !before.contains(&window.handle);
    if own {
        brought.windows = vec![window.handle];
    }
    let by = if read.is_some() {
        "a read of the window, whose title has not the page's,"
    } else {
        "the page's title in the window's"
    };
    let (page, read) = match read {
        Some(read) => (read.shows(&title), read),
        // The title can be there before the page is.
        None => holds(&mut platform, window.handle, &title),
    };
    println!(
        "{}: `open` of an http address this test serves, on the person's desktop, {said} after \
         {returned} ms; {} has the page in a window {}, found by {by} {found_after} ms after the \
         call; the window read back shows the page: {page}, {} ms after the call, among {} \
         elements; this test's site was asked {asked} times",
        if page { "RAN" } else { "NOT VERIFIED" },
        window.app,
        if own {
            "that was not there before, which is asked to close"
        } else {
            "that was open before, which is left open with the page in it"
        },
        opening.elapsed().as_millis(),
        read.elements
    );
    if !page {
        println!(
            "NOT VERIFIED: the browser has the page and shows another: its window is titled {:?}, \
             and a read of it has the documents {:?} and the tabs {:?}",
            window.title, read.documents, read.tabs
        );
    }
    says_who_has_the_keyboard(&mut platform, window.handle);
}
