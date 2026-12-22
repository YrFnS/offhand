//! `open` on the agent's own desktop: one classic app, by its name, as a
//! process started on that desktop.
//!
//! The shell is not asked to open anything there: what it opens lands on
//! the desktop the shell is on, the person's. So the app is the Start menu
//! entry `pick` chooses, as on the person's desktop, and what is started is
//! the program file that entry names, with the arguments the entry holds
//! and none from the caller. The entry may also be named by the file name
//! of its program (`program`): it is the same entry, started the same way.
//!
//! Three things are refused before anything is started, each read from the
//! entry or from the list of processes and never found out by a start:
//! - a packaged app (one from the Store, or one Windows ships as a
//!   package). Windows starts those itself, on the person's desktop and in
//!   front, whatever desktop is named. Its entry holds the full name of its
//!   package and no program file; a classic app's holds the file and no
//!   package (179 entries read on Windows 11: 142 and 37, none with both).
//! - an entry that names no program file: a folder, a document, a page.
//! - a program that already runs outside this desktop. An app that allows
//!   one instance hands a second start to the first, whose window is on the
//!   person's desktop and may come to the front there.
//!
//! A folder is refused too, and an address that is not a web address: the
//! app that shows it is the shell's to choose, and it would show it to the
//! person. A web address goes to a browser started here, and a browser
//! opened by its name is started as that one is, on a profile folder of
//! offhand's own (see `own_desktop::browser`).
//!
//! Known limits. Nothing here works around them; `PLAN.md` holds each as an
//! open question.
//! - A host or a launcher. The refusals look at the entry's own program
//!   file. A program that asks the shell, COM or package activation to show
//!   something (Control Panel's `control.exe`, an installer through
//!   `msiexec.exe`, a launcher that hands off to an instance already
//!   running) can put a window on the person's desktop, outside the job. A
//!   review counted 31 of 103 classic entries on one Windows 11 machine
//!   that start a host or a launcher. None was started, so nobody has seen
//!   it happen.
//! - A program that starts between the look at the running processes and
//!   the start is not caught.
//! - An app's name opens with no question, as in drive mode, and here
//!   nobody sees the app: a command shell (`cmd.exe`, `powershell.exe`)
//!   starts unseen. Nothing can be typed into it while `type` is refused on
//!   this desktop.
//! - `offhand act` makes the desktop for one run, so its lines name the
//!   elements of a snapshot the caller was never shown. Each element is
//!   read again when its line runs and judged by the role and name it has
//!   then, so a risky name still asks; a caller can still press a control
//!   it did not mean. `offhand mcp` shows the snapshot first.
//! - The source test that forbids the call that switches the input desktop
//!   searches for the call's name. A link name written with an escape
//!   would pass it.

use std::cell::OnceCell;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{OpenTarget, pick};
use offhand_core::text::printable;
use windows::Win32::Foundation::{CloseHandle, HANDLE, PROPERTYKEY, STILL_ACTIVE};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::IShellItem2;
use windows::core::{GUID, Interface};

use crate::mapping::same_program;
use crate::open::{self, Installed, on_shell_thread};
use crate::own_desktop::OwnDesktop;
use crate::window_list::image_path;

/// How long an app that is ending is given to be gone: up to 3 s was seen of
/// Edge, on a computer with other work.
pub(crate) const ENDED: Duration = Duration::from_secs(10);

/// How long `wait_for_ended` waits between two looks.
const LOOK: Duration = Duration::from_millis(20);

/// `System.Link.TargetParsingPath`: the file a Start menu entry starts.
const TARGET: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
    pid: 2,
};
/// `System.Link.Arguments`: what the entry puts after it.
const ARGUMENTS: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x436f2667_14e2_4feb_b30a_146c53b5b674),
    pid: 100,
};
/// `System.AppUserModel.PackageFullName`: the package of a packaged app.
const PACKAGE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 21,
};

/// What a Start menu entry says of itself, as far as `open` reads it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) target: Option<String>,
    pub(crate) arguments: Option<String>,
    pub(crate) package: Option<String>,
}

/// A program file to start, and what follows it on its command line.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Program {
    pub(crate) path: String,
    pub(crate) arguments: String,
}

fn unsupported(message: String) -> Error {
    Error::new(ErrorCode::Unsupported, message)
}

/// The name of the app `target` names. A folder or an address is
/// `unsupported`, and `open` asks this first, so neither gets as far as the
/// Start menu, let alone the shell. Core refuses them before this (see
/// `session::own_desktop` there); this holds for any other caller.
pub(crate) fn app_name(target: &OpenTarget) -> Result<&str, Error> {
    match target {
        OpenTarget::App(name) => Ok(name),
        OpenTarget::Address(_) | OpenTarget::Folder(_) => Err(unsupported(
            "on the agent's own desktop `open` starts an app by its name. The app that shows \
             a folder or an address is the person's own, on their desktop, so nothing was opened"
                .to_owned(),
        )),
    }
}

/// Starts the app `target` names on `own`, or fails having started
/// nothing. `names` and `timeout` are as for `open::open`; the app's first
/// window is given `timeout` to come as well.
pub(crate) fn open(
    own: &OwnDesktop,
    target: &OpenTarget,
    names: usize,
    timeout: Duration,
) -> Result<(), Error> {
    // A web address is for the browser this desktop has for itself.
    if let OpenTarget::Address(address) = target {
        return crate::own_desktop::browser::open(own, address, names, timeout);
    }
    let asked = app_name(target)?;
    let name = asked.to_owned();
    let found = on_shell_thread(timeout, move || {
        let apps = open::apps().map_err(|error| open::failed("list its apps", &error))?;
        let (called, entry) = chosen(&apps, &name, names)?;
        program(&called, entry)
    })?;
    start(own, &found, timeout)?;
    own.opened.note(asked, &found.path);
    Ok(())
}

/// Starts `found` on `own`, unless it runs elsewhere already.
fn start(own: &OwnDesktop, found: &Program, timeout: Duration) -> Result<(), Error> {
    // A browser runs on a profile folder of offhand's own, never on the one
    // its Start menu entry would give it, which is the person's.
    if crate::own_desktop::browser::is_browser(&found.path) {
        return crate::own_desktop::browser::open_named(own, &found.path, timeout);
    }
    wait_for_ended(&found.path, ENDED)?;
    if runs_elsewhere(&found.path, |process| own.holds(process))? {
        return Err(Error::new(
            ErrorCode::Refused,
            format!(
                "`{}` is already running outside the agent's own desktop. A second start could \
                 hand over to that one and bring its window to the front of the person's \
                 screen, so nothing was started",
                printable(&found.path)
            ),
        ));
    }
    own.start(&found.path, &found.arguments, timeout)
}

/// What the one entry among `apps` that `name` opens says of itself, and
/// what to call it: the entry of that Start menu name, called as the caller
/// wrote it, or the one whose program has that file name, called by its own
/// name (see `program::choose`). An entry found by its program is read
/// once, so the program that starts is the one it was found by. It needs
/// COM, so call it inside `on_shell_thread`. It starts nothing.
pub(crate) fn chosen(
    apps: &[Installed],
    name: &str,
    names: usize,
) -> Result<(String, Entry), Error> {
    let shown: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
    let read_all = OnceCell::new();
    let file = |place: usize| {
        let every = || apps.iter().map(|app| read(app).ok()).collect();
        let all: &Vec<Option<Entry>> = read_all.get_or_init(every);
        all[place].as_ref().and_then(file_name)
    };
    let place = crate::program::choose(&shown, name, names, file)?;
    let found = read_all.into_inner().and_then(|mut all| all[place].take());
    match found {
        Some(entry) => Ok((apps[place].name.clone(), entry)),
        None => Ok((name.to_owned(), read(&apps[place])?)),
    }
}

/// The file name, in lower case, of the program `entry` starts, when
/// `program` takes it for a classic app's; nothing for any other entry.
pub(crate) fn file_name(entry: &Entry) -> Option<String> {
    let started = program("", entry.clone()).ok()?;
    let file = Path::new(&started.path).file_name()?;
    Some(file.to_string_lossy().to_lowercase())
}

/// What the one Start menu entry among `apps` that is called `name` says
/// of itself. It needs COM, so call it inside `on_shell_thread`. It starts
/// nothing.
pub(crate) fn entry_among(apps: &[Installed], name: &str, names: usize) -> Result<Entry, Error> {
    let shown: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
    read(&apps[pick(&shown, name, names)?])
}

/// What the Start menu entry `picked` says of itself.
pub(crate) fn read(picked: &Installed) -> Result<Entry, Error> {
    let entry: IShellItem2 =
        (picked.entry.cast()).map_err(|error| open::failed("say which app that is", &error))?;
    let read = |key: PROPERTYKEY| {
        // SAFETY: `entry` is a live shell item and the pointer is to `key`.
        let text = unsafe { entry.GetString(&raw const key) }.ok()?;
        // SAFETY: the call succeeded, so `text` points at text that ends in
        // a zero, and it stays allocated until the next statement.
        let read = unsafe { text.to_string() }.ok();
        // SAFETY: the shell allocated `text` for its caller to free with
        // this call, and nothing reads it afterwards.
        unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
        read.filter(|text| !text.is_empty())
    };
    Ok(Entry {
        target: read(TARGET),
        arguments: read(ARGUMENTS),
        package: read(PACKAGE),
    })
}

/// The program `entry`, the Start menu entry called `name`, starts, when
/// it is a classic app's. A package is looked at first: an entry that has
/// one is refused whatever else it holds.
pub(crate) fn program(name: &str, entry: Entry) -> Result<Program, Error> {
    let name = printable(name.trim());
    if entry.package.is_some() {
        return Err(unsupported(format!(
            "`{name}` is a packaged app, one from the Store or one Windows ships as a package. \
             Windows starts a packaged app itself, on the person's desktop and in front, \
             whatever desktop is asked for, so nothing was started; the agent's own desktop \
             runs classic apps only"
        )));
    }
    let program = entry.target.filter(|path| {
        let ending = path.len().checked_sub(4).and_then(|at| path.get(at..));
        ending.is_some_and(|ending| ending.eq_ignore_ascii_case(".exe"))
    });
    match program {
        Some(path) => Ok(Program {
            path,
            arguments: entry.arguments.unwrap_or_default(),
        }),
        None => Err(unsupported(format!(
            "the Start menu's entry `{name}` names no program file, so there is nothing to \
             start on the agent's own desktop; nothing was opened"
        ))),
    }
}

/// Whether a process that runs the program file at `path`, or one of the
/// same file name in another folder, is running now and is not `ours`: one
/// the own desktop's job holds. A process Windows will not open, which is
/// one of another user or of the system, is not looked at. Nor is one that
/// has `ended`: it takes over no start.
pub(crate) fn runs_elsewhere(path: &str, ours: impl Fn(HANDLE) -> bool) -> Result<bool, Error> {
    elsewhere(path, ours).map(|processes| !processes.is_empty())
}

/// The id of every process that makes `runs_elsewhere` true.
pub(crate) fn elsewhere(path: &str, ours: impl Fn(HANDLE) -> bool) -> Result<Vec<u32>, Error> {
    of_program(path, |process| !ended(process) && !ours(process))
}

/// Waits until no process of the program at `path` is one that has `ended`,
/// for `most` at the longest: until it is gone it keeps its files locked, and
/// an app that allows one instance may take it for that one.
pub(crate) fn wait_for_ended(path: &str, most: Duration) -> Result<(), Error> {
    let started = Instant::now();
    while !of_program(path, ended)?.is_empty() && started.elapsed() < most {
        sleep(LOOK);
    }
    Ok(())
}

/// The id of every process that `wanted` is true of and that runs the
/// program file at `path`, or one of the same file name.
fn of_program(path: &str, wanted: impl Fn(HANDLE) -> bool) -> Result<Vec<u32>, Error> {
    let mut processes = processes()?;
    processes.retain(|&process| {
        // SAFETY: the call takes no pointer; an id that names no process
        // fails.
        let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) };
        let Ok(handle) = opened else {
            return false;
        };
        let same = image_path(handle).is_some_and(|theirs| same_program(path, &theirs));
        let kept = same && wanted(handle);
        // SAFETY: `handle` came from `OpenProcess` above and is closed once.
        _ = unsafe { CloseHandle(handle) };
        kept
    });
    Ok(processes)
}

/// Whether the process has its exit code, which it gets when its end begins.
/// Windows lists it until that end is done: Edge's processes, ended with the
/// job of a session that was killed, stayed listed for up to 3 s.
pub(crate) fn ended(process: HANDLE) -> bool {
    let mut code = 0_u32;
    // SAFETY: the handle is open, and the pointer is to `code`.
    let asked = unsafe { GetExitCodeProcess(process, &raw mut code) };
    asked.is_ok() && code != STILL_ACTIVE.0 as u32
}

/// The id of every process Windows lists now.
fn processes() -> Result<Vec<u32>, Error> {
    let mut ids = vec![0_u32; 1024];
    loop {
        let (room, mut used) = ((ids.len() * size_of::<u32>()) as u32, 0_u32);
        // SAFETY: the call writes at most `room` bytes into `ids`, which
        // holds that many, and how many it wrote into `used`.
        unsafe { EnumProcesses(ids.as_mut_ptr(), room, &raw mut used) }.map_err(|error| {
            Error::new(
                ErrorCode::Io,
                format!(
                    "Windows could not list the running processes: {}",
                    error.message()
                ),
            )
        })?;
        // A list that filled the room may have been cut short.
        if used < room {
            ids.truncate(used as usize / size_of::<u32>());
            return Ok(ids);
        }
        ids.resize(ids.len() * 2, 0);
    }
}
