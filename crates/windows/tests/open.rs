//! `open` on the real desktop. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test open -- --ignored --nocapture`,
//! when no Character Map is running.
//!
//! The test opens Character Map by its Start-menu name, once, and stops
//! that one process if it can tell it from every other: it must be the
//! only `charmap.exe` that is new, and Windows must have made it no
//! earlier than the call. It asks that through a handle it keeps, and ends
//! the process through the same handle, so what it stops is what it asked
//! about. A Character Map it cannot tell from its own it leaves running,
//! and says so. It posts no input, and prints no name of any other app.
//!
//! A second test opens a folder it makes in the temporary folder, and knows
//! the window by that folder's name in its title. The app that shows folders
//! is the person's own, so the test stops no process: it asks that one
//! window to close, and removes the folder. Two more open a web address,
//! on the agent's own desktop and in the person's own browser: they are in
//! `open/address.rs`, which says what they end and what they leave open.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_page_site;
#[path = "open/started.rs"]
mod started;
// Named to come after the tests of this file. The script runs the tests of a
// file one at a time, and they ran in the order of their names: the last of
// these starts the person's browser, and in the one run on GitHub's runner
// where the folder's test came after it, `open` of the folder had no answer
// in 5 s.
#[path = "open/address.rs"]
mod web_address;

use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::{OpenTarget, Platform, Window, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
use windows::core::PWSTR;

const PATIENCE: Duration = Duration::from_secs(10);
/// How long a second Character Map, started at the same moment as the
/// first, is given to show among the processes.
const SETTLE: Duration = Duration::from_secs(1);
/// How many app names an error may list: none is printed here.
const NAMES: usize = 0;

/// The ids of the Character Map processes that run right now.
fn character_maps() -> Vec<u32> {
    let listed = Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq charmap.exe", "/FO", "CSV", "/NH"])
        .output()
        .expect("Windows ships tasklist");
    let fields = |line: &str| -> Vec<String> {
        let unquoted = line.split(',').map(|field| field.trim_matches('"'));
        unquoted.map(str::to_owned).collect()
    };
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .map(fields)
        .filter(|fields| fields[0].eq_ignore_ascii_case("charmap.exe"))
        .filter_map(|fields| fields.get(1)?.parse().ok())
        .collect()
}

/// A moment as Windows stamps it on a process: 100-nanosecond steps.
fn steps(time: FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

/// The moment it is now, on the clock a process's start is stamped from or
/// on one that is never ahead of it.
fn now() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTimeAsFileTime(now: *mut FILETIME);
    }
    let mut now = FILETIME::default();
    // SAFETY: the pointer is to `now`, which the call fills.
    unsafe { GetSystemTimeAsFileTime(&raw mut now) };
    steps(now)
}

/// One process, held open. The handle names that process and no other, and
/// Windows gives its id to no other process while the handle is held: what
/// is asked through the handle and what is ended through it is one thing.
struct Process(HANDLE);

impl Process {
    /// The process that has the id `pid` right now, opened with the rights
    /// to ask about it and to end it, or nothing when Windows opens none.
    fn held(pid: u32) -> Option<Self> {
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE;
        // SAFETY: the call takes no pointer; an id that names no process
        // makes it fail.
        unsafe { OpenProcess(rights, false, pid) }.ok().map(Self)
    }

    /// When Windows made it, or nothing when it will not say.
    fn made(&self) -> Option<u64> {
        let mut times = [FILETIME::default(); 4];
        let [made, exited, kernel, user] = times.each_mut().map(|time| time as *mut FILETIME);
        // SAFETY: the handle is open with the right this call needs, and
        // each pointer is to a `FILETIME` of `times`, which the call fills.
        let asked = unsafe { GetProcessTimes(self.0, made, exited, kernel, user) };
        asked.ok().map(|()| steps(times[0]))
    }

    /// Whether the program it runs is Character Map's. The id it was opened
    /// by came from a list read a moment earlier, so the handle is asked.
    fn is_character_map(&self) -> bool {
        let mut path = [0_u16; 1024];
        let mut length = path.len() as u32;
        let text = PWSTR(path.as_mut_ptr());
        // SAFETY: the handle is open with the right this call needs, `text`
        // points at `path`, and `length` says how many characters `path`
        // has room for and is set to how many the call wrote.
        let asked = unsafe {
            QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, text, &raw mut length)
        };
        let path = String::from_utf16_lossy(&path[..length as usize]);
        let file = path.rsplit('\\').next();
        asked.is_ok() && file.is_some_and(|file| file.eq_ignore_ascii_case("charmap.exe"))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle was opened in `held` and is closed once.
        _ = unsafe { CloseHandle(self.0) };
    }
}

/// The id of the process that made `window`; 0 when the window is gone.
fn maker(window: WindowHandle) -> u32 {
    let mut pid = 0;
    // SAFETY: the pointer is to `pid`, which the call fills, and a handle
    // that names no window makes the call do nothing.
    unsafe { GetWindowThreadProcessId(HWND(window.0 as usize as *mut c_void), Some(&raw mut pid)) };
    pid
}

/// The process this test started, held by the handle it was told apart
/// through, and ended through that handle when the test ends, however it
/// ends. Until the test has told its own process from every other, it
/// holds none and ends none.
struct Mine(Option<Process>);

impl Drop for Mine {
    fn drop(&mut self) {
        if let Some(process) = &self.0 {
            // SAFETY: the handle is open with the right to end its process.
            // A process that has ended already makes the call fail.
            _ = unsafe { TerminateProcess(process.0, 1) };
        }
    }
}

/// Asks again until `ask` answers or patience runs out.
fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

fn app(name: &str) -> OpenTarget {
    OpenTarget::App(name.to_owned())
}

#[test]
#[ignore = "opens Character Map on the real desktop"]
fn opens_character_map_by_its_start_menu_name() {
    // Before anything can panic. It stops nothing until it is told which.
    let mut mine = Mine(None);
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    let ran_before = character_maps();
    let windows_before: Vec<WindowHandle> = {
        let windows = platform.windows().unwrap();
        windows.iter().map(|window| window.handle).collect()
    };
    let new = || -> Vec<u32> {
        let now = character_maps();
        now.into_iter()
            .filter(|pid| !ran_before.contains(pid))
            .collect()
    };

    // A part of the name, and a name no app has, open nothing.
    let looking = Instant::now();
    for name in ["Character", "no app of this name 7f3a"] {
        let refused = platform.open(&app(name), NAMES).unwrap_err();
        assert_eq!(refused.code, ErrorCode::InvalidCommand, "{name}");
    }
    let looked = looking.elapsed() / 2;
    sleep(SETTLE);
    let strays = new().len();
    if strays > 0 {
        println!(
            "NOT VERIFIED: {strays} charmap.exe started while two names were refused, which \
             this test cannot tell from its own; it stopped none, left {strays} running and \
             opened nothing"
        );
        return;
    }
    println!(
        "RAN: a part of the name and an unknown name were refused and started no process; \
         reading the list of apps took about {} ms",
        looked.as_millis()
    );

    // The whole name, in another case, opens the app.
    let called = now();
    let opening = Instant::now();
    let opened = platform.open(&app("character map"), NAMES);
    let returned = opening.elapsed();
    // Whatever the call answered, a Character Map may have started: the
    // processes are looked at first, and the answer after.
    if wait_for(|| Some(new()).filter(|new| !new.is_empty())).is_some() {
        sleep(SETTLE);
    }
    let started = new();
    // Each is held from here on, so the one that is ended is the one that
    // was asked what it runs and when it was made.
    let mut since: Vec<(u32, Process)> = {
        let held = started.iter();
        let held = held.filter_map(|pid| Some((*pid, Process::held(*pid)?)));
        let its = |(_, process): &(u32, Process)| {
            process.is_character_map() && process.made().is_some_and(|at| at >= called)
        };
        held.filter(its).collect()
    };
    let made_since = since.len();
    let (1, 1, Some((pid, own))) = (started.len(), made_since, since.pop()) else {
        println!(
            "NOT VERIFIED: {} new charmap.exe, {made_since} of them made after the call, so \
             this test cannot tell one as its own; it stopped none and left {} running",
            started.len(),
            started.len()
        );
        opened.unwrap();
        assert!(
            !started.is_empty(),
            "`open` returned without an error and no charmap.exe started"
        );
        return;
    };
    mine.0 = Some(own);
    opened.unwrap();
    println!(
        "RAN: open \"character map\" started one charmap.exe, made after the call; the call \
         took {} ms",
        returned.as_millis()
    );

    let is_its =
        |window: &Window| maker(window.handle) == pid && !windows_before.contains(&window.handle);
    let window = wait_for(|| platform.windows().unwrap().into_iter().find(is_its));
    let Some(window) = window else {
        panic!("NOT VERIFIED: the new charmap.exe showed no window");
    };
    println!(
        "RAN: its window was listed {} ms after the call",
        opening.elapsed().as_millis()
    );
    says_who_has_the_keyboard(&mut platform, window.handle);
}

/// Prints whether `window`, which `open` opened, is the one with the keyboard.
fn says_who_has_the_keyboard(platform: &mut WindowsPlatform, window: WindowHandle) {
    // A window that is going to come to the front does so within a moment.
    let has_the_keyboard = |_| {
        let windows = platform.windows();
        let mut windows = windows.expect("the open windows are listed").into_iter();
        let has = windows.any(|now| now.handle == window && now.focused);
        has || {
            sleep(Duration::from_millis(100));
            false
        }
    };
    if (0..20).any(has_the_keyboard) {
        println!("RAN: the window `open` opened is the one with the keyboard");
    } else {
        println!(
            "NOT VERIFIED: the window `open` opened did not get the keyboard in this run; \
             Windows decides whether a new window may come to the front"
        );
    }
}

/// A folder this test made, and the window that shows it once that is
/// known. When the test ends, however it ends, that window is asked to
/// close and the folder is removed.
struct Folder(PathBuf, Option<WindowHandle>);

impl Drop for Folder {
    fn drop(&mut self) {
        if let Some(window) = self.1 {
            let window = HWND(window.0 as usize as *mut c_void);
            // SAFETY: the call takes no pointer, and a handle that names no
            // window makes it fail.
            _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        // A window that showed the folder holds it a moment longer.
        _ = wait_for(|| fs::remove_dir(&self.0).ok());
    }
}

#[test]
#[ignore = "opens a folder of its own in the app that shows folders on the real desktop"]
fn opens_a_folder_by_its_path() {
    let name = format!("offhand-open-folder-{}", std::process::id());
    let mut folder = Folder(std::env::temp_dir().join(&name), None);
    fs::create_dir_all(&folder.0).expect("the temporary folder can be written");
    let path = folder.0.to_str().expect("its path is text").to_owned();
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    let before: Vec<WindowHandle> = {
        let windows = platform.windows().unwrap();
        windows.iter().map(|window| window.handle).collect()
    };

    let opening = Instant::now();
    let opened = platform.open(&OpenTarget::Folder(path), NAMES);
    let returned = opening.elapsed().as_millis();
    opened.expect("a folder that is there opens");
    // The app that shows folders puts the folder's name in the window's title.
    let is_its = |window: &Window| window.title.contains(&name) && !before.contains(&window.handle);
    let window = wait_for(|| platform.windows().unwrap().into_iter().find(is_its));
    let Some(window) = window else {
        println!(
            "NOT VERIFIED: `open` of a folder returned without an error after {returned} ms, \
             and no new window with the folder's name in its title was listed in {} s",
            PATIENCE.as_secs()
        );
        return;
    };
    folder.1 = Some(window.handle);
    println!(
        "RAN: `open` of a folder this test made returned after {returned} ms, and a new window \
         with the folder's name in its title was listed {} ms after the call",
        opening.elapsed().as_millis()
    );
    says_who_has_the_keyboard(&mut platform, window.handle);
}
