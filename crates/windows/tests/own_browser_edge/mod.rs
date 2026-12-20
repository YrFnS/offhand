//! What the browser spike asks Windows beyond `own_desk`: a job that ends
//! every process in it, Edge started in that job on a named desktop with a
//! profile of its own, and a thread on the person's desktop that watches
//! their window in front, the window that has their keyboard, and whether a
//! window of the job's processes turns up among theirs. Part of
//! `own_browser`.
//!
//! Of the person's windows it takes the handle and the id of the process
//! that made it, no more.

use std::ffi::c_void;
use std::fs;
use std::io::ErrorKind;
use std::marker::PhantomData;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateProcessW, OpenProcess, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, ResumeThread, STARTUPINFOW, TerminateProcess,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

/// A job of this test's own. Windows ends every process in it when its
/// last handle closes, which is this one: when the job is dropped, and when
/// the test is killed and drops nothing.
pub struct Job(HANDLE);

impl Job {
    pub fn new() -> Self {
        // SAFETY: no security attributes and no name are given, which the
        // call allows: nothing else is to open this job.
        let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.expect("Windows makes a job");
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: the pointer and the size are those of `limits`, which is
        // the structure this class of information takes.
        unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        }
        .expect("Windows sets up a job");
        Self(job)
    }

    /// Ends every process in the job now.
    pub fn end(&self) {
        // SAFETY: the handle is open until this is dropped.
        _ = unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.end();
        // SAFETY: the handle was opened in `new` and is closed once, here.
        _ = unsafe { CloseHandle(self.0) };
    }
}

/// Starts `program` on the desktop called `desktop`, inside `job`, with
/// `arguments` after its own path, and gives the id of its process. The
/// process starts suspended and runs only once it is in the job, as an app
/// that `OwnDesktop::start` starts does.
fn start(job: &Job, desktop: &str, program: &Path, arguments: &str) -> Result<u32, String> {
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let mut line = wide(&format!("\"{}\" {arguments}", program.display()));
    let mut desktop = wide(desktop);
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpDesktop: PWSTR(desktop.as_mut_ptr()),
        ..Default::default()
    };
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: the path, the command line and the desktop's name each end in
    // a zero and outlive the call, which may write to the command line and
    // to `made`; `startup` says its own size. The process inherits no
    // handle.
    unsafe {
        CreateProcessW(
            &HSTRING::from(program.as_os_str()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_SUSPENDED,
            None,
            PCWSTR::null(),
            &raw const startup,
            &raw mut made,
        )
    }
    .map_err(|error| format!("Windows did not start it: {}", error.message()))?;
    // SAFETY: both handles came from `CreateProcessW` just above and are
    // open, and each is closed once. The process has not run when it is put
    // in the job; one that cannot be put there or let go is ended.
    let begun = unsafe {
        let joined = AssignProcessToJobObject(job.0, made.hProcess);
        let begun = joined.is_ok() && ResumeThread(made.hThread) != u32::MAX;
        if !begun {
            _ = TerminateProcess(made.hProcess, 1);
        }
        _ = CloseHandle(made.hThread);
        _ = CloseHandle(made.hProcess);
        begun
    };
    if begun {
        Ok(made.dwProcessId)
    } else {
        Err("it could not be put in the job and let run, so it was ended".to_owned())
    }
}

/// Edge on the desktop called `desktop`, inside `job`, on a profile of its
/// own in `folder`, which is made anew, showing `page` from a file there by
/// its `file:` address. Gives the id of the process started. The flags are
/// those of `foreground::apps::edge`, which the canary judges: without the
/// last three, Edge signs a new profile in to the Microsoft account of the
/// person logged on to Windows.
pub fn edge(job: &Job, desktop: &str, folder: &Path, page: &str) -> Result<u32, String> {
    let program = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|programs| PathBuf::from(programs).join("Microsoft/Edge/Application/msedge.exe"))
        .find(|program| program.exists())
        .ok_or("Edge is not installed")?;
    match fs::remove_dir_all(folder) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("an earlier run's folder is still there: {error}")),
    }
    let file = folder.join("page.html");
    let written = fs::create_dir(folder).and_then(|()| fs::write(&file, page));
    written.map_err(|error| format!("the temporary folder could not be written: {error}"))?;
    let address = file.display().to_string().replace('\\', "/");
    let arguments = format!(
        "--user-data-dir=\"{}\" --no-first-run --disable-features=msImplicitSignin \
         --disable-sync --disable-extensions \"file:///{}\"",
        folder.join("profile").display(),
        address.replace(' ', "%20")
    );
    start(job, desktop, &program, &arguments)
}

/// Ends the Edge processes that have `folder` in their command line, which
/// no other Edge was given, and gives how many there were: asked once the
/// job has ended, those that outlived it. None when Windows did not say.
pub fn outlived(folder: &Path) -> Option<usize> {
    let script = format!(
        "$left = @(Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | Where-Object {{ \
         $_.CommandLine -and $_.CommandLine.Contains('{}') }}); $left | ForEach-Object {{ \
         Stop-Process -Id $_.ProcessId -Force }}; $left.Count",
        folder.display()
    );
    let asked = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&asked.stdout).trim().parse().ok()
}

/// The person's window in front and the window that has their keyboard.
fn persons() -> (usize, usize) {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the first call takes no argument; the pointer is to `info`,
    // which says its own size and which the second call fills for the
    // thread that has the keyboard.
    unsafe {
        let front = GetForegroundWindow();
        _ = GetGUIThreadInfo(0, &raw mut info);
        (front.0 as usize, info.hwndFocus.0 as usize)
    }
}

/// The top-level windows of the calling thread's desktop that a process in
/// `job` made.
fn of_the_job(job: HANDLE) -> Vec<usize> {
    unsafe extern "system" fn collect(hwnd: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the pointer `of_the_job` gave `EnumWindows`,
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
    // Each process is asked about once a look, however many windows it has.
    let mut asked: Vec<(u32, bool)> = Vec::new();
    found.retain(|&window| {
        let mut process = 0_u32;
        // SAFETY: the pointer is to `process`, which the call fills; a
        // handle that names no window leaves it zero.
        unsafe { GetWindowThreadProcessId(HWND(window as *mut c_void), Some(&raw mut process)) };
        if let Some(&(_, held)) = asked.iter().find(|(known, _)| *known == process) {
            return held;
        }
        let held = holds(job, process);
        asked.push((process, held));
        held
    });
    found
}

/// Whether the process with the id `process` is in `job`. A process Windows
/// will not open, one of another user or of the system, is not.
fn holds(job: HANDLE, process: u32) -> bool {
    // SAFETY: the call takes no pointer; an id that names no process fails.
    let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) };
    let Ok(opened) = opened else {
        return false;
    };
    let mut held = BOOL::default();
    // SAFETY: both handles are open, and the pointer is to `held`.
    let asked = unsafe { IsProcessInJob(opened, Some(job), &raw mut held) };
    // SAFETY: `opened` came from `OpenProcess` above and is closed once.
    _ = unsafe { CloseHandle(opened) };
    asked.is_ok() && held.as_bool()
}

/// What the watch saw of the person's desktop.
pub struct Seen {
    pub looks: u32,
    /// Each different answer to (window in front, window with the
    /// keyboard), in order, with the milliseconds since the watch began
    /// before it: one when neither changed.
    pub person: Vec<(u128, (usize, usize))>,
    /// The windows of the job's processes that were among the person's.
    pub ours: Vec<usize>,
}

/// A thread on the person's desktop that looks every 5 ms. It cannot
/// outlive the job, whose handle it reads.
pub struct Watched<'job> {
    stop: Arc<AtomicBool>,
    seen: JoinHandle<Seen>,
    job: PhantomData<&'job Job>,
}

/// Watches the person's desktop. The moment a window of a process in `job`
/// is among the person's, every process in the job is ended.
pub fn watch(job: &Job) -> Watched<'_> {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let job_number = job.0.0 as usize;
    // A thread started here is on the person's desktop (see `own_desk`).
    let seen = spawn(move || {
        let job = HANDLE(job_number as *mut c_void);
        let began = Instant::now();
        let mut seen = Seen {
            looks: 0,
            person: vec![(0, persons())],
            ours: Vec::new(),
        };
        while !stopped.load(Ordering::Relaxed) {
            seen.looks += 1;
            let now = persons();
            if seen.person.last().map(|(_, person)| *person) != Some(now) {
                seen.person.push((began.elapsed().as_millis(), now));
            }
            let ours = of_the_job(job);
            if !ours.is_empty() {
                // SAFETY: the job outlives this thread (see `Watched`).
                _ = unsafe { TerminateJobObject(job, 1) };
            }
            for window in ours {
                if !seen.ours.contains(&window) {
                    seen.ours.push(window);
                }
            }
            sleep(Duration::from_millis(5));
        }
        seen
    });
    Watched {
        stop,
        seen,
        job: PhantomData,
    }
}

impl Watched<'_> {
    /// Ends the thread and gives what it saw.
    pub fn end(self) -> Seen {
        self.stop.store(true, Ordering::Relaxed);
        self.seen.join().expect("the watch ends")
    }
}
