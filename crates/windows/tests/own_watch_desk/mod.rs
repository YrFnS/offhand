//! What the tests of the watch window ask Windows: what the person has in
//! front and under the keyboard, where the watch window is, what a picture
//! of the display holds there, and what the process has cost.

mod screen;

use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::Watch;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{
    CaptureTarget, ElementAction, OpenTarget, Platform, Window, WindowHandle,
};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, GetProcessTimes, PROCESS_CREATION_FLAGS,
    PROCESS_INFORMATION, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GUITHREADINFO, GWL_EXSTYLE, GetGUIThreadInfo, GetWindowDisplayAffinity,
    GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
    PostMessageW, SHOW_WINDOW_CMD, SetWindowDisplayAffinity, ShowWindowAsync,
    WDA_EXCLUDEFROMCAPTURE, WINDOW_DISPLAY_AFFINITY, WM_CLOSE,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::own_desk::{find, in_front, on_the_persons_desktop, same_front, wait_for};

/// Held by each test: `open` starts no second Character Map while one runs.
pub static ALONE: Mutex<()> = Mutex::new(());

/// The person's window in front with its process, and the window that has
/// their keyboard.
pub type Person = ((usize, u32), usize);

pub fn person() -> Person {
    let keyboard = on_the_persons_desktop(|| {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..GUITHREADINFO::default()
        };
        // SAFETY: the pointer is to `info`, which says its own size; no
        // thread id asks about the thread of the window in front.
        _ = unsafe { GetGUIThreadInfo(0, &raw mut info) };
        info.hwndFocus.0 as usize
    });
    (in_front(), keyboard)
}

/// Holds the person's window in front and their keyboard to `before`.
pub fn same(before: Person) {
    same_front(before.0);
    assert_eq!(person().1, before.1, "the person's keyboard went elsewhere");
}

/// The watch window of this program as a thread on the person's desktop
/// finds it, which finds no window of another desktop: its handle, its
/// place, its extended styles and whether it is shown.
pub fn watch_window() -> Option<(usize, Bounds, u32, bool)> {
    on_the_persons_desktop(|| {
        let (mut process, mut rect) = (0_u32, RECT::default());
        // SAFETY: the class is a constant string that ends in a zero and
        // no title is asked for; each pointer is to a local the call fills.
        unsafe {
            // Another offhand on this computer may show a watch window too.
            let (class, mut last) = (w!("offhand watch window"), None);
            let window = loop {
                let window = FindWindowExW(None, last, class, PCWSTR::null()).ok()?;
                GetWindowThreadProcessId(window, Some(&raw mut process));
                if process == std::process::id() {
                    break window;
                }
                last = Some(window);
            };
            GetWindowRect(window, &raw mut rect).ok()?;
            let place = Bounds {
                x: rect.left,
                y: rect.top,
                width: (rect.right - rect.left) as u32,
                height: (rect.bottom - rect.top) as u32,
            };
            let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
            let shown = IsWindowVisible(window).as_bool();
            Some((window.0 as usize, place, style, shown))
        }
    })
}

/// Whether `window` is still a window, asked from the person's desktop.
pub fn exists(window: usize) -> bool {
    // SAFETY: the call accepts any value and only says whether it is a window.
    on_the_persons_desktop(move || unsafe { IsWindow(Some(HWND(window as *mut c_void))) }.as_bool())
}

/// Asks the watch window to close, or with `how` shows it that way, as any
/// program on the person's desktop can: neither waits for it to be done.
pub fn told(window: usize, how: Option<SHOW_WINDOW_CMD>) {
    on_the_persons_desktop(move || {
        let window = HWND(window as *mut c_void);
        // SAFETY: both calls take the handle and numbers by value and only
        // put a request in the queue of the window's thread.
        unsafe {
            match how {
                Some(how) => _ = ShowWindowAsync(window, how),
                None => _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)),
            }
        }
    });
}

/// A Character Map on a desktop of offhand's that offhand did not start:
/// this test did, as any program may, so no job of offhand's holds it.
/// Dropping it ends it, which nothing else would.
pub struct Stranger(PROCESS_INFORMATION);

impl Stranger {
    pub fn start(desktop: &str) -> Self {
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        let (mut line, mut desktop) = (wide("charmap.exe"), wide(desktop));
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            ..Default::default()
        };
        let mut made = PROCESS_INFORMATION::default();
        let (line, none) = (PWSTR(line.as_mut_ptr()), PROCESS_CREATION_FLAGS(0));
        // SAFETY: the command line and the desktop's name each end in a
        // zero and outlive the call, which may write to the line and to
        // `made`; `startup` says its own size.
        unsafe {
            let (startup, made) = (&raw const startup, &raw mut made);
            CreateProcessW(
                None,
                Some(line),
                None,
                None,
                false,
                none,
                None,
                None,
                startup,
                made,
            )
        }
        .expect("Character Map starts on the desktop named");
        Self(made)
    }
}

impl Drop for Stranger {
    fn drop(&mut self) {
        // SAFETY: both handles came from `CreateProcessW`, name the process
        // this test started and no other, and are closed once, here.
        unsafe {
            _ = TerminateProcess(self.0.hProcess, 0);
            WaitForSingleObject(self.0.hProcess, 5000);
            _ = CloseHandle(self.0.hThread);
            _ = CloseHandle(self.0.hProcess);
        }
    }
}

/// Which captures Windows keeps the watch window out of, as Windows says.
pub fn affinity(window: usize) -> u32 {
    let mut affinity = 0_u32;
    // SAFETY: the pointer is to `affinity`, which the call fills.
    unsafe { GetWindowDisplayAffinity(HWND(window as *mut c_void), &raw mut affinity) }
        .expect("Windows says what the window's display affinity is");
    affinity
}

/// Lets the watch window into captures of the display, or keeps it out.
pub fn capturable(window: usize, affinity: WINDOW_DISPLAY_AFFINITY) {
    // SAFETY: the window is one of this process, as the call asks.
    unsafe { SetWindowDisplayAffinity(HWND(window as *mut c_void), affinity) }
        .expect("the watch window is this program's");
}

/// What a picture of the person's main display holds where `place` is: a
/// picture offhand takes itself, as `offhand screenshot --display 1` does.
pub fn pictured(place: Bounds) -> Vec<u8> {
    on_the_persons_desktop(move || {
        let person = WindowsPlatform::new(Duration::from_secs(5));
        let mut person = person.expect("UI Automation starts");
        let shot = person.capture(CaptureTarget::Display(1));
        let shot = shot.expect("the person's main display is captured");
        let left = (place.x - shot.bounds.x) as usize;
        let top = (place.y - shot.bounds.y) as usize;
        let row = |row| (row * shot.width as usize + left) * 3;
        (top..top + place.height as usize)
            .flat_map(|at| shot.rgb[row(at)..row(at) + place.width as usize * 3].to_vec())
            .collect()
    })
}

pub fn colours(rgb: &[u8]) -> usize {
    let mut colours: Vec<&[u8; 3]> = rgb.as_chunks::<3>().0.iter().collect();
    colours.sort_unstable();
    colours.dedup();
    colours.len()
}

/// How many pixels two pictures of one size differ in.
pub fn differing(one: &[u8], other: &[u8]) -> usize {
    assert_eq!(one.len(), other.len(), "two pictures of one place");
    let pixels = one.as_chunks::<3>().0.iter().zip(other.as_chunks::<3>().0);
    pixels.filter(|(a, b)| a != b).count()
}

/// The processor time this process has used, in the kernel and outside it.
fn cpu() -> Duration {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: the handle is this process's own, which is never closed,
    // and each pointer is to a `FILETIME` of `times`.
    unsafe { GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user) }
        .expect("a process may ask for its own times");
    let ticks =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Duration::from_nanos((ticks(times[2]) + ticks(times[3])) * 100)
}

/// A desktop of offhand's own with a Character Map on it, and what the
/// person had before.
pub struct Own {
    pub platform: WindowsPlatform,
    pub window: WindowHandle,
    pub before: Person,
    _alone: MutexGuard<'static, ()>,
}

pub fn own() -> Own {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let before = person();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let character_map = OpenTarget::App("Character Map".to_owned());
    let opened = platform.open(&character_map, 10);
    crate::own_desk::probe::step(&format!("opening Character Map said {opened:?}"));
    opened.expect("Character Map opens on the desktop of its own");
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("charmap");
    let listed = wait_for(|| {
        let windows = platform.windows();
        let windows = windows.expect("the desktop's windows are listed");
        windows.into_iter().find(is_it)
    });
    Own {
        window: listed.expect("Character Map has a window there").handle,
        platform,
        before,
        _alone: alone,
    }
}

impl Own {
    /// Shows the desktop as `watch` says, and gives the watch window: its
    /// handle, its place and its extended styles.
    pub fn show(&mut self, watch: &Watch) -> (usize, Bounds, u32) {
        let started = Instant::now();
        let shown = self.platform.show_own_desktop(watch);
        let found = watch_window();
        crate::own_desk::probe::step(&format!("showing it said {shown:?}; found {found:?}"));
        shown.expect("the watch window is made");
        let (window, place, style, visible) = found.expect("it is on their desktop");
        println!(
            "TIMING: the watch window was on the person's desktop {} ms after it was asked for",
            started.elapsed().as_millis()
        );
        assert!(visible, "the watch window is hidden");
        // What the shipped code asked of Windows, read back from Windows:
        // the watch window is kept out of every capture of the display.
        let kept_out = affinity(window) == WDA_EXCLUDEFROMCAPTURE.0;
        assert!(kept_out, "the watch window is not kept out of captures");
        same(self.before);
        (window, place, style)
    }

    /// Puts `text` in Character Map's field, which changes what it shows.
    pub fn set(&mut self, text: &str) {
        let root = self.platform.snapshot(self.window).expect("it is read");
        let field = find(&root, Role::TextField, "Characters to copy :");
        let set = ElementAction::SetValue(text.to_owned());
        let done = self.platform.act(field.handle, &set);
        done.expect("the field is set");
    }

    /// The processor time this process used while `work` ran twenty times,
    /// a tenth of a second apart, in percent of one core.
    pub fn cost(&mut self, mut work: impl FnMut(&mut Self, u32)) -> f64 {
        let (started, used) = (Instant::now(), cpu());
        for round in 0..20 {
            work(self, round);
            sleep(Duration::from_millis(100));
        }
        (cpu() - used).as_secs_f64() * 100.0 / started.elapsed().as_secs_f64()
    }
}
