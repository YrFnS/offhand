//! The windows a measurement runs on. Each is started here, found by the
//! process that owns it, and stopped by that process's id. Nothing here
//! brings a window to the front or reads a window it did not start: of any
//! other window it takes the handle, whether it is shown, and the id of the
//! process that owns it, no more.

use std::fs;
use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GA_ROOTOWNER, GW_OWNER, GetAncestor, GetForegroundWindow,
    GetWindow, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{BOOL, PCWSTR, w};

pub const PATIENCE: Duration = Duration::from_secs(15);
/// The window that shows a packaged app's content inside its frame.
const CORE_WINDOW: PCWSTR = w!("Windows.UI.Core.CoreWindow");
const CALCULATORS: [&str; 2] = ["CalculatorApp.exe", "Calculator.exe"];

/// A window of ours, whose process is stopped when the test ends, however
/// it ends.
pub struct Started {
    pub window: HWND,
    stop: Stop,
}

enum Stop {
    /// The process this test program started owns the window.
    Child(Child),
    /// Calculator, which Windows started for us, by its process id.
    Calculator(u32),
    /// A browser, with the name of its program and the folder that holds
    /// its profile and its page.
    Browser(Child, String, PathBuf),
}

impl Started {
    /// The folder that holds the profile of the Edge `edge` started, there
    /// until this is dropped. None for any other window.
    pub fn profile(&self) -> Option<PathBuf> {
        match &self.stop {
            Stop::Browser(_, _, folder) => Some(folder.join("profile")),
            Stop::Child(_) | Stop::Calculator(_) => None,
        }
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        match &mut self.stop {
            Stop::Child(process) => stop(process),
            Stop::Calculator(process) => {
                let id = process.to_string();
                _ = quiet("taskkill.exe").args(["/PID", &id, "/F"]).status();
                // Gone before the next one starts, which must find none running.
                let gone = || CALCULATORS.iter().all(|image| running(image).is_empty());
                _ = wait_for(Duration::from_secs(5), || gone().then_some(()));
            }
            Stop::Browser(browser, image, folder) => {
                stop(browser);
                let end = "Stop-Process -Id $_.ProcessId -Force";
                _ = of_the_folder(image, folder, end).status();
                // A process that has just been stopped holds its files a moment longer.
                let removed = || fs::remove_dir_all(&*folder).ok();
                _ = wait_for(Duration::from_secs(5), removed);
            }
        }
    }
}

/// PowerShell that does `then` with each process of the browser `image`
/// that has `folder` in its command line, which no other browser was given.
fn of_the_folder(image: &str, folder: &Path, then: &str) -> Command {
    let mut command = powershell(&format!(
        "Get-CimInstance Win32_Process -Filter \"Name='{image}'\" | \
         Where-Object {{ $_.CommandLine -and $_.CommandLine.Contains('{}') }} | \
         ForEach-Object {{ {then} }}",
        folder.display()
    ));
    command.stderr(Stdio::null());
    command
}

fn stop(process: &mut Child) {
    _ = process.kill();
    _ = process.wait();
}

/// A command that opens no console window and prints nothing.
fn quiet(program: &str) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW.0);
    command.stdin(Stdio::null()).stdout(Stdio::null());
    command
}

fn powershell(script: &str) -> Command {
    let mut command = quiet("powershell.exe");
    command.args(["-NoProfile", "-STA", "-Command", script]);
    command
}

/// Asks again until `ask` answers or `patience` runs out.
pub fn wait_for<T>(patience: Duration, mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + patience;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

pub fn foreground() -> HWND {
    // SAFETY: the call takes no argument.
    unsafe { GetForegroundWindow() }
}

/// True when `window`, or a window it owns such as a dialog, is in front.
pub fn in_front(window: HWND) -> bool {
    let front = foreground();
    // SAFETY: a handle that names no window makes the call return null.
    front == window || unsafe { GetAncestor(front, GA_ROOTOWNER) } == window
}

pub fn top_level() -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the pointer `top_level` gave `EnumWindows`,
        // which calls back only on that thread and before it returns, so
        // the vector is alive and nothing else touches it.
        let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
        found.push(hwnd);
        true.into()
    }

    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: `collect` turns the parameter back into the vector it points
    // to, and the vector outlives the call.
    _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut found as isize)) };
    found
}

/// The id of the process that made the window, or zero for a handle that
/// names no window.
fn process(hwnd: HWND) -> u32 {
    let mut process = 0_u32;
    // SAFETY: the pointer is to `process`, which the call fills.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut process)) };
    process
}

/// The visible window of the process `id` that no other window owns: its
/// own, or the frame Windows puts around a packaged app.
fn window_of(id: u32) -> Option<HWND> {
    wait_for(PATIENCE, || shown_of(&[id]))
}

/// `window_of` for any of the processes `ids`, as it is now.
fn shown_of(ids: &[u32]) -> Option<HWND> {
    let shows = |&hwnd: &HWND| {
        // SAFETY: a handle that names no window makes each call fail.
        let (visible, owned) = unsafe { (IsWindowVisible(hwnd), GetWindow(hwnd, GW_OWNER)) };
        // SAFETY: as above, and the class name is a literal that ends in a zero.
        let content = unsafe { FindWindowExW(Some(hwnd), None, CORE_WINDOW, PCWSTR::null()) };
        let of_one = |hwnd: HWND| ids.contains(&process(hwnd));
        visible.as_bool() && owned.is_err() && (of_one(hwnd) || content.is_ok_and(of_one))
    };
    top_level().into_iter().find(shows)
}

fn started(mut process: Child, what: &str) -> Started {
    let Some(window) = window_of(process.id()) else {
        stop(&mut process);
        panic!("{what} opens a window");
    };
    Started {
        window,
        stop: Stop::Child(process),
    }
}

pub fn character_map() -> Started {
    let process = Command::new("charmap.exe").spawn();
    started(
        process.expect("Windows ships Character Map"),
        "Character Map",
    )
}

/// A window that the PowerShell `script` builds and shows until it is stopped.
pub fn scripted(script: &str) -> Started {
    let process = powershell(script).spawn();
    started(process.expect("Windows ships PowerShell"), "the script")
}

/// `scripted`, by the PowerShell `shell`: Windows PowerShell, or PowerShell 7
/// (`pwsh`), whose Windows Forms and WPF are those of .NET and not of .NET
/// Framework. The window may take `waits` times `PATIENCE` to show: that of
/// PowerShell 7 took more than 30 s at times on GitHub's runner.
pub fn scripted_by(shell: &str, script: &str, waits: u32) -> Result<Started, String> {
    let mut command = quiet(shell);
    command.args(["-NoProfile", "-STA", "-Command", script]);
    let process = command.spawn().map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            format!("no {shell}")
        } else {
            format!("{shell} did not start: {error}")
        }
    })?;
    let id = process.id();
    // From here on, dropping this stops the process.
    let mut started = Started {
        window: HWND::default(),
        stop: Stop::Child(process),
    };
    let window = (0..waits).find_map(|_| window_of(id));
    let waited = PATIENCE * waits;
    started.window = window.ok_or(format!("{shell} showed no window within {waited:?}"))?;
    Ok(started)
}

/// The ids of the processes that run the program `image`.
fn running(image: &str) -> Vec<u32> {
    let filter = format!("IMAGENAME eq {image}");
    let mut list = quiet("tasklist.exe");
    list.args(["/FI", &filter, "/FO", "CSV", "/NH"]);
    let listed = list.stdout(Stdio::piped()).output();
    let listed =
        String::from_utf8_lossy(&listed.expect("Windows ships tasklist").stdout).into_owned();
    let id = |line: &str| line.split("\",\"").nth(1)?.parse().ok();
    listed.lines().filter_map(id).collect()
}

/// Calculator, unless one is running already: that one is not ours.
pub fn calculator() -> Result<Started, &'static str> {
    let calculators = || CALCULATORS.iter().flat_map(|image| running(image)).next();
    if calculators().is_some() {
        return Err("a Calculator that this test did not start is running");
    }
    // This program only asks Windows to start the app, then ends.
    let asked = Command::new("calc.exe").status();
    asked.map_err(|_| "calc.exe did not run")?;
    let id = wait_for(PATIENCE, calculators).ok_or("no Calculator process appeared")?;
    let stop = Stop::Calculator(id);
    match window_of(id) {
        Some(window) => Ok(Started { window, stop }),
        None => {
            drop(Started {
                window: HWND::default(),
                stop,
            });
            Err("Calculator opened no window")
        }
    }
}

/// Makes `folder` anew. A run that was cut short leaves its folder behind,
/// and a later run with the same process id would find that run's profile
/// in it, not one of its own.
fn fresh(folder: &Path) -> Result<(), &'static str> {
    match fs::remove_dir_all(folder) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err("the temporary folder of an earlier run could not be removed"),
    }
    // Fails on a folder that is still there.
    fs::create_dir(folder).map_err(|_| "the temporary folder could not be written")
}

#[test]
fn a_folder_an_earlier_run_left_is_made_anew() {
    use std::os::windows::fs::OpenOptionsExt;
    let name = format!("offhand-foreground-fresh-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let old = folder.join("profile/Local State");
    assert_eq!(fresh(&folder), Ok(()), "none was there");
    let written = fs::create_dir_all(folder.join("profile")).and_then(|()| fs::write(&old, "old"));
    written.expect("the temporary folder can be written");
    // Held as a browser that still runs holds its profile: not to be removed.
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(&old);
    let held = held.expect("the file was just written");
    let kept = Err("the temporary folder of an earlier run could not be removed");
    assert_eq!(fresh(&folder), kept);
    drop(held);
    assert_eq!(fresh(&folder), Ok(()));
    assert_eq!(fs::read_dir(&folder).expect("it was made anew").count(), 0);
    fs::remove_dir(&folder).expect("it is empty");
}

/// Edge on a profile of its own in a new temporary folder, showing `page`.
pub fn edge(page: &str) -> Result<Started, &'static str> {
    let program = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|folder| PathBuf::from(folder).join("Microsoft/Edge/Application/msedge.exe"))
        .find(|program| program.exists())
        .ok_or("Edge is not installed")?;
    let folder = std::env::temp_dir().join(format!("offhand-foreground-{}", std::process::id()));
    let file = folder.join("page.html");
    fresh(&folder)?;
    fs::write(&file, page).map_err(|_| "the temporary folder could not be written")?;
    let mut profile = std::ffi::OsString::from("--user-data-dir=");
    profile.push(folder.join("profile"));
    // Without the last three, Edge signs a new profile in to the Microsoft
    // account of the person logged on to Windows, also in a guest window,
    // then syncs that person's extensions into it and opens their pages.
    // With them, a profile was seen to stay without an account (Edge 159).
    // The second feature, off, keeps the person's history out of it.
    let browser = Command::new(program)
        .arg(profile)
        .arg("--no-first-run")
        .arg("--disable-features=msImplicitSignin,msEdgeOnRampImport")
        .arg("--disable-sync")
        .arg("--disable-extensions")
        .arg(&file)
        .spawn()
        .map_err(|_| "Edge did not start")?;
    let id = browser.id();
    // From here on, dropping this stops Edge and removes the folder.
    let mut started = Started {
        window: HWND::default(),
        stop: Stop::Browser(browser, "msedge.exe".to_owned(), folder),
    };
    started.window = window_of(id).ok_or("Edge opened no window")?;
    Ok(started)
}

/// A browser that is not Edge, `program`, on a profile of its own in a new
/// temporary folder, showing `page`. `arguments` is given the folder of the
/// profile, which is there and empty, and gives what the command line holds
/// before the page. The window is that of whichever of the browser's
/// processes has the folder in its command line and shows one: the process
/// Firefox is started as starts another, and that one shows the window.
pub fn browser(
    program: &Path,
    page: &str,
    arguments: impl FnOnce(&Path) -> std::io::Result<Vec<String>>,
) -> Result<Started, String> {
    let image = program.file_name().unwrap_or_default();
    let image = image.to_string_lossy().into_owned();
    let folder = format!("offhand-foreground-{}-{image}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let (file, profile) = (folder.join("page.html"), folder.join("profile"));
    fresh(&folder)?;
    let written = fs::create_dir(&profile).and_then(|()| fs::write(&file, page));
    let arguments = written.and_then(|()| arguments(&profile));
    let arguments = arguments.map_err(|_| "the temporary folder could not be written")?;
    let mut browser = Command::new(program);
    // A process of the browser's that outlived the test would hold open the
    // output it was handed down, and whoever reads that would wait for it.
    let none = Stdio::null;
    browser.stdin(none()).stdout(none()).stderr(none());
    let browser = browser.args(arguments).arg(&file).spawn();
    let browser = browser.map_err(|error| format!("it did not start: {error}"))?;
    // From here on, dropping this stops the browser and removes the folder.
    let mut started = Started {
        window: HWND::default(),
        stop: Stop::Browser(browser, image.clone(), folder.clone()),
    };
    let mut ids: Vec<u32> = Vec::new();
    let shown = || {
        let mut ours = of_the_folder(&image, &folder, "$_.ProcessId");
        let ours = ours.stdout(Stdio::piped()).output().ok()?;
        let ours = String::from_utf8_lossy(&ours.stdout).into_owned();
        ids = ours
            .lines()
            .filter_map(|id| id.trim().parse().ok())
            .collect();
        shown_of(&ids)
    };
    let window = wait_for(2 * PATIENCE, shown);
    let none = || format!("none of its processes, {ids:?} at last, showed a window within 30 s");
    started.window = window.ok_or_else(none)?;
    Ok(started)
}

/// Gets `target` out of the front in the one way allowed: opening one more
/// Character Map and leaving it to Windows whether that comes to the
/// front. True when `target` is not in front.
pub fn behind(target: HWND, cover: &mut Option<Started>) -> bool {
    if !in_front(target) {
        return true;
    }
    let newer = character_map();
    let left = wait_for(Duration::from_secs(3), || (!in_front(target)).then_some(()));
    // The older one is not in front now, so closing it moves nothing.
    *cover = Some(newer);
    left.is_some()
}
