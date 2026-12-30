//! A WinUI 3 window for a desktop of offhand's own, for the test of what
//! such a window takes there. GitHub's runner has no WinUI 3 app and no
//! Windows App SDK runtime, so the stand-in is built where its test runs:
//! `dotnet build` restores the SDK's WinUI package from nuget.org and builds
//! `stand_in/` in the target folder, unpackaged and with the SDK's files
//! beside the program, so nothing is installed. Where no .NET SDK is
//! installed, or nuget.org is out of reach, none is built and the test says
//! so.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::platform::{Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GUITHREADINFO, GetClassNameW, GetGUIThreadInfo, GetWindowThreadProcessId,
};
use windows::core::BOOL;

use crate::own_desk::{runs, wait_for};

/// The files of the stand-in's project.
const PROJECT: [(&str, &str); 6] = [
    ("StandIn.csproj", include_str!("stand_in/StandIn.csproj")),
    ("app.manifest", include_str!("stand_in/app.manifest")),
    ("App.xaml", include_str!("stand_in/App.xaml")),
    ("App.xaml.cs", include_str!("stand_in/App.xaml.cs")),
    ("MainWindow.xaml", include_str!("stand_in/MainWindow.xaml")),
    (
        "MainWindow.xaml.cs",
        include_str!("stand_in/MainWindow.xaml.cs"),
    ),
];

/// How long the build may take before it is ended: the job that runs these
/// tests on GitHub's runner has 45 minutes for all of them.
const BUILD: Duration = Duration::from_secs(240);

/// What `dotnet` is told: no compiler is kept running for a later build,
/// which would outlive this one for minutes.
const BUILDS: [&str; 5] = [
    "build",
    "StandIn.csproj",
    "--nologo",
    "-p:Platform=x64",
    "-p:UseSharedCompilation=false",
];

/// Builds the stand-in in a folder of the target folder and gives its
/// program. An error says what kept it from being built, and ends with the
/// last lines the build wrote.
pub fn built() -> Result<PathBuf, String> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("own_winui");
    let unwritten = |failed: std::io::Error| {
        let folder = folder.display();
        format!("the stand-in's project could not be written to {folder}: {failed}")
    };
    fs::create_dir_all(&folder).map_err(unwritten)?;
    for (name, text) in PROJECT {
        fs::write(folder.join(name), text).map_err(unwritten)?;
    }
    let log = folder.join("build.log");
    let said = fs::File::create(&log).map_err(unwritten)?;
    let also = said.try_clone().map_err(unwritten)?;
    let started = Instant::now();
    let mut build = Command::new("dotnet")
        .args(BUILDS)
        .current_dir(&folder)
        // No report of the build to Microsoft, and no process of it left
        // behind: one would hold what this test writes to open after it.
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_CLI_DO_NOT_USE_MSBUILD_SERVER", "true")
        .env("MSBUILDDISABLENODEREUSE", "1")
        .stdin(Stdio::null())
        .stdout(said)
        .stderr(also)
        .spawn()
        .map_err(|failed| format!("no .NET SDK builds the stand-in here (`dotnet`): {failed}"))?;
    let ended = loop {
        match build.try_wait() {
            Ok(None) if started.elapsed() < BUILD => sleep(Duration::from_millis(200)),
            Ok(Some(ended)) => break Some(ended),
            Ok(None) | Err(_) => {
                // With every process it started, which `kill` leaves.
                let id = build.id().to_string();
                let mut tree = Command::new("taskkill");
                tree.args(["/T", "/F", "/PID", &id]);
                _ = tree.stdout(Stdio::null()).stderr(Stdio::null()).status();
                _ = build.kill();
                _ = build.wait();
                break None;
            }
        }
    };
    let took = started.elapsed();
    let wrote = last_lines(&log, 40);
    let Some(ended) = ended else {
        return Err(format!(
            "the build of the stand-in was ended after {took:.0?}; it wrote last:\n{wrote}"
        ));
    };
    match found(&folder.join("bin"), "StandIn.exe") {
        Some(program) if ended.success() => {
            println!("RAN: the WinUI stand-in was built in {took:.0?}");
            Ok(program)
        }
        program => Err(format!(
            "the build of the stand-in ended with {ended} after {took:.0?}, a program of it \
             there: {}; it wrote last:\n{wrote}",
            program.is_some()
        )),
    }
}

/// The last `most` lines of `file` that say something.
fn last_lines(file: &Path, most: usize) -> String {
    let text = fs::read(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    lines[lines.len().saturating_sub(most)..].join("\n")
}

/// The file called `name` under `folder`, wherever the build put it.
fn found(folder: &Path, name: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = found(&path, name) {
                return Some(found);
            }
        } else if path.file_name().is_some_and(|file| file == name) {
            return Some(path);
        }
    }
    None
}

/// The window of the stand-in whose process is `process`, once the desktop
/// lists it. None when it lists none within a minute, or the process ended.
pub fn shown(platform: &mut WindowsPlatform, process: u32) -> Option<WindowHandle> {
    for _ in 0..6 {
        let listed = wait_for(|| {
            let mut windows = platform.windows().ok()?.into_iter();
            let window = windows.find(|window| window.title == "stand-in");
            window.map(|window| window.handle)
        });
        if listed.is_some() || !runs(process) {
            return listed;
        }
    }
    None
}

/// Why the stand-in at `program` shows no window, as far as anything says:
/// whether its process runs, what the desktop lists, what the stand-in wrote
/// when it ended, and what Windows logged of it.
pub fn unshown(platform: &mut WindowsPlatform, process: u32, program: &Path) -> String {
    let windows = platform.windows().unwrap_or_default();
    let listed: Vec<String> = windows
        .iter()
        .map(|window| format!("{:?} of {}", window.title, window.app))
        .collect();
    let wrote = fs::read_to_string(program.with_file_name("failed.txt"));
    let wrote = wrote.unwrap_or_else(|_| "nothing".to_owned());
    // The newest 30 entries of the log of applications, as text.
    let logged = Command::new("wevtutil")
        .args(["qe", "Application", "/c:30", "/rd:true", "/f:text"])
        .stdin(Stdio::null())
        .output();
    let logged = logged.map(|said| String::from_utf8_lossy(&said.stdout).into_owned());
    let logged = logged.unwrap_or_default();
    let of_it: Vec<&str> = logged
        .split("Event[")
        .filter(|entry| entry.contains("StandIn"))
        .flat_map(str::lines)
        .filter(|line| !line.trim().is_empty())
        .take(60)
        .collect();
    format!(
        "its process still runs: {}; the desktop lists {listed:?}\nthe stand-in wrote of its \
         end: {wrote}\nWindows logged of it:\n{}",
        runs(process),
        of_it.join("\n")
    )
}

/// Each window inside `window`, with the name of its class: a WinUI window
/// has windows of its own inside it, and its elements are none of them.
pub fn inside(window: WindowHandle) -> Vec<(HWND, String)> {
    unsafe extern "system" fn collect(hwnd: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the pointer `inside` gave `EnumChildWindows`,
        // which calls back only on that thread and before it returns, so
        // the vector is alive and nothing else touches it.
        let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
        found.push(hwnd);
        true.into()
    }

    let mut found: Vec<HWND> = Vec::new();
    let window = HWND(window.0 as usize as *mut _);
    // SAFETY: `collect` turns the parameter back into the vector it points
    // to, and the vector outlives the call.
    _ = unsafe { EnumChildWindows(Some(window), Some(collect), LPARAM(&raw mut found as isize)) };
    let named = |inside: HWND| (inside, class(inside));
    found.into_iter().map(named).collect()
}

/// The name of the class of `window`, empty for a handle that names none.
fn class(window: HWND) -> String {
    let mut class = [0_u16; 128];
    // SAFETY: the slice is live for the call, which writes no more than its
    // length into it.
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length.min(class.len())])
}

/// Which window the thread of `window` has as the one with its keyboard and
/// as its active one, each by its class: what Windows itself says of a
/// window that is on no desktop with a keyboard.
pub fn thread_has(window: WindowHandle) -> String {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a handle that names no window makes the first call return 0;
    // the pointer is to `info`, which says its own size and which the second
    // call fills.
    let read = unsafe {
        let thread = GetWindowThreadProcessId(HWND(window.0 as usize as *mut _), None);
        GetGUIThreadInfo(thread, &raw mut info)
    };
    let (keyboard, active) = (class(info.hwndFocus), class(info.hwndActive));
    format!(
        "{read:?}: the keyboard in a window of class {keyboard:?}, active one of class {active:?}"
    )
}
