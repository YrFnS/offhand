//! `open` of a web address on the agent's own desktop: a browser started
//! there, on a profile folder of offhand's own.
//!
//! The shell is not asked: it would show the address in the person's
//! browser, on their desktop. The browser is the first of the Start menu
//! entries the `browser.apps` setting names that this computer has, found
//! as `open` finds an app, and what is started is that entry's program
//! file with a command line offhand writes whole: the profile folder, the
//! flags that keep the profile without an account, the file's own flags,
//! and the address, which is one `OpenTarget::of` read as an `http` or
//! `https` address and so holds no space, no quote and no `\`.
//!
//! The profile folder is never the person's. It is one offhand made (see
//! `offhand_core::config::own_folder`), and one session has it at a time:
//! the session holds the folder's mark file open, shared with nobody, until
//! its desktop ends. With `browser.keep_profile` off the folder is emptied
//! before the browser starts and after the desktop's apps have ended.
//!
//! A browser that already runs outside this desktop. An app is refused
//! here when its program already runs elsewhere, since a second start may
//! hand over to the first (see `own_open`). A Chromium-family browser keeps
//! one instance for each profile folder and hands over only to the one on
//! the same folder: with Edge open on the person's desktop on one profile,
//! Edge started here on another showed its page here, none of its windows
//! was among the person's, and the person's Edge kept its one window, that
//! window's title and its place (3 runs on Windows 11, Edge 159). So the
//! browser is started beside one that runs elsewhere when two things are
//! seen, and refused as any app is when either is not:
//! - a process of that program elsewhere has a message-only window of the
//!   class Chromium's one-instance-per-folder rule answers on. A program
//!   that has none does not show that it keeps that rule, whatever the
//!   config file calls it.
//! - no such window on the person's desktop is named for offhand's profile
//!   folder, which is how Chromium finds the instance to hand over to.
//!
//! Of a window of the person's desktop this reads its class, by asking for
//! windows of that class, and the id of the process that made it.
//!
//! Known limits, beside those of `own_open`:
//! - A browser the config file names that is not Chromium-family and is
//!   not running ignores the profile folder and starts here on the
//!   person's own profile, as `open` of its name does today.
//! - A flag the config file adds reaches the browser as written.
//! - A page can ask the browser for an address of another scheme, which
//!   the browser would hand to an app of the person's. Whether it asks in
//!   its own window first was not run here, and nothing here refuses the
//!   press that would answer yes.
//! - A second session at the same time is refused the folder and shows no
//!   address until it is given one of its own.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::{Browser, MARK, PROFILE_FLAG, own_folder};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::OpenTarget;
use offhand_core::text::printable;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, HWND_MESSAGE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::OwnDesktop;
use crate::open::{self, on_shell_thread};
use crate::own_open::{self, Entry};
use crate::platform::WindowsPlatform;

/// The class of the message-only window a Chromium-family browser answers
/// a second start on: one for each profile folder, named for that folder.
const INSTANCE_CLASS: PCWSTR = w!("Chrome_MessageWindow");

/// The code Windows gives for a file another process holds open unshared.
const SHARING_VIOLATION: i32 = 32;

/// How long an emptied profile folder is given to let go of its files once
/// the browser was ended: its processes end a moment after their job does.
const EMPTIED: Duration = Duration::from_secs(5);

fn unsupported(message: String) -> Error {
    Error::new(ErrorCode::Unsupported, message)
}

/// Shows `address` in the browser of `own`, started there, or fails having
/// started nothing. `names` and `timeout` are as for `own_open::open`.
pub(crate) fn open(
    own: &OwnDesktop,
    address: &str,
    names: usize,
    timeout: Duration,
) -> Result<(), Error> {
    let address = web_address(address)?;
    let Some(settings) = &own.browser else {
        return Err(unsupported(
            "this desktop of the agent's own was given no browser settings, so it shows no \
             address; nothing was opened"
                .to_owned(),
        ));
    };
    let apps = settings.apps.clone();
    let program = on_shell_thread(timeout, move || {
        let installed = open::apps().map_err(|error| open::failed("list its apps", &error))?;
        first_program(&apps, |name| own_open::entry_among(&installed, name, names))
    })?;
    let profile = own.profile(settings)?;
    let others = own_open::elsewhere(&program, |process| own.holds(process))?;
    if !others.is_empty() {
        let folder = profile.folder.clone();
        // On a thread of its own, which is on the person's desktop: a
        // message-only window is found from the desktop it is on.
        let seen = on_shell_thread(timeout, move || Ok(instances(&others, &folder)))?;
        apart(&program, seen)?;
    }
    let line = arguments(&profile.folder, settings.flags(), &address);
    own.start(&program, &line, timeout)
}

/// `address` as the browser is given it: an `http` or `https` address, as
/// `OpenTarget::of` reads it. Core refuses any other before this (see
/// `session::own_desktop` there); this holds for any other caller.
pub(crate) fn web_address(address: &str) -> Result<String, Error> {
    let read = OpenTarget::of(address)?;
    match &read {
        OpenTarget::Address(text) if read.shown_by_a_browser() => Ok(text.clone()),
        OpenTarget::Address(_) | OpenTarget::Folder(_) | OpenTarget::App(_) => Err(unsupported(
            "on the agent's own desktop `open` shows an `http` or `https` address in a browser \
             of its own. Any other address is shown by an app of the person's, on their \
             desktop, so nothing was opened"
                .to_owned(),
        )),
    }
}

/// The program file of the first of `wanted`, Start menu names, that is a
/// classic app here: `read` gives what the entry called a name says. A
/// name no entry has, or two have, and a packaged app are passed over.
pub(crate) fn first_program(
    wanted: &[String],
    read: impl Fn(&str) -> Result<Entry, Error>,
) -> Result<String, Error> {
    let program = |name: &String| own_open::program(name, read(name).ok()?).ok();
    let found = wanted.iter().find_map(program);
    found.map(|program| program.path).ok_or_else(|| {
        let named: Vec<String> = wanted.iter().map(|name| printable(name.trim())).collect();
        unsupported(format!(
            "none of the browsers the setting browser.apps names ({}) is a classic app in this \
             computer's Start menu, so there is no browser to show an address in on the \
             agent's own desktop; nothing was opened",
            named.join(", ")
        ))
    })
}

/// What follows the browser's program file on its command line.
pub(crate) fn arguments<'a>(
    folder: &Path,
    flags: impl Iterator<Item = &'a str>,
    address: &str,
) -> String {
    let folder = folder.display().to_string();
    // A `\` before the closing quote would take the quote for its own.
    let mut line = format!(
        "{PROFILE_FLAG}=\"{}\"",
        folder.trim_end_matches(['\\', '/'])
    );
    for flag in flags {
        line.push(' ');
        line.push_str(flag);
    }
    // After `--` a browser reads no flag, whatever an address looks like.
    line.push_str(" -- ");
    line.push_str(address);
    line
}

/// What the person's desktop shows of the browser's program running there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Instances {
    /// A process of it has a window of `INSTANCE_CLASS`.
    pub(crate) per_folder: bool,
    /// A window of that class is named for offhand's profile folder.
    pub(crate) on_ours: bool,
}

/// Looks, from the desktop the calling thread is on, for the windows of
/// `INSTANCE_CLASS`: whether one of `processes` made one, and whether one
/// is named `folder`.
pub(super) fn instances(processes: &[u32], folder: &Path) -> Instances {
    let (mut per_folder, mut after) = (false, HWND::default());
    // SAFETY: the class is a literal that ends in a zero and no name is
    // given; `after` is null or the window the call before gave.
    while let Ok(found) = unsafe {
        FindWindowExW(
            Some(HWND_MESSAGE),
            Some(after),
            INSTANCE_CLASS,
            PCWSTR::null(),
        )
    } {
        let mut process = 0_u32;
        // SAFETY: the pointer is to `process`, which the call fills; a
        // window that has gone leaves it zero.
        unsafe { GetWindowThreadProcessId(found, Some(&raw mut process)) };
        per_folder |= processes.contains(&process);
        after = found;
    }
    let name = HSTRING::from(folder.as_os_str());
    // SAFETY: both strings end in a zero and outlive the call.
    let named = unsafe { FindWindowExW(Some(HWND_MESSAGE), None, INSTANCE_CLASS, &name) };
    Instances {
        per_folder,
        on_ours: named.is_ok(),
    }
}

/// `refused` unless `seen` says that the browser at `program`, which runs
/// outside the agent's own desktop, would leave a start on offhand's
/// profile folder to itself (see the module's note).
pub(crate) fn apart(program: &str, seen: Instances) -> Result<(), Error> {
    let why = if !seen.per_folder {
        "it does not show that it keeps an instance apart for each profile folder, as a \
         Chromium-family browser does, so a second start could hand over to that one and bring \
         its window to the front of the person's screen"
    } else if seen.on_ours {
        "one of them runs on offhand's own profile folder, so a second start would hand the \
         address over to that one, on the person's screen"
    } else {
        return Ok(());
    };
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` is already running outside the agent's own desktop, and {why}; nothing was \
             started",
            printable(program)
        ),
    ))
}

/// The profile folder, while one session has it: the session holds its
/// mark file open, shared with nobody.
pub(crate) struct Profile {
    pub(crate) folder: PathBuf,
    keep: bool,
    _mark: File,
}

impl Profile {
    /// Takes `folder` for this session, making it when it is not there,
    /// and empties it unless it is to be kept. `invalid_config` for a
    /// folder offhand may not use, `refused` for one another session has.
    pub(crate) fn take(folder: &Path, keep: bool) -> Result<Self, Error> {
        let shown = printable(&folder.display().to_string());
        if !folder.is_absolute() {
            return Err(unsupported(format!(
                "the browser's profile folder `{shown}` (browser.profile) is no whole path, and \
                 offhand found no data folder of its own to take it from; nothing was started"
            )));
        }
        own_folder(folder)?;
        let failed = |to: &str, error: &io::Error| {
            let message = format!(
                "Windows could not {to} the browser's profile folder `{shown}` \
                 (browser.profile): {error}; nothing was started"
            );
            Error::new(ErrorCode::Io, message)
        };
        fs::create_dir_all(folder).map_err(|error| failed("make", &error))?;
        let mut mark = OpenOptions::new();
        mark.write(true).create(true).truncate(false).share_mode(0);
        let mark = mark.open(folder.join(MARK)).map_err(|error| {
            if error.raw_os_error() != Some(SHARING_VIOLATION) {
                return failed("mark", &error);
            }
            let message = format!(
                "another session of offhand has its browser on the profile folder `{shown}` \
                 (browser.profile), and one browser runs on a profile at a time. End that \
                 session, or give this one another folder; nothing was started"
            );
            Error::new(ErrorCode::Refused, message)
        })?;
        if !keep {
            empty(folder).map_err(|error| failed("empty", &error))?;
        }
        Ok(Self {
            folder: folder.to_path_buf(),
            keep,
            _mark: mark,
        })
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let until = Instant::now() + EMPTIED;
        while !self.keep && empty(&self.folder).is_err() && Instant::now() < until {
            sleep(Duration::from_millis(50));
        }
    }
}

/// Removes all that `folder` holds but its mark file. A link in it is
/// removed and not followed. What cannot be removed stops nothing else
/// from being: the first such error is given once the rest is gone.
fn empty(folder: &Path) -> io::Result<()> {
    let mut kept = Ok(());
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_name() == MARK {
            continue;
        }
        let removed = if entry.file_type()?.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path).or_else(|_| fs::remove_dir(&path))
        };
        kept = kept.and(removed);
    }
    kept
}

impl OwnDesktop {
    /// The profile folder this desktop's browser runs on, taken at the
    /// first call and held until the desktop is dropped.
    fn profile(&self, settings: &Browser) -> Result<&Profile, Error> {
        if let Some(taken) = self.profile.get() {
            return Ok(taken);
        }
        let taken = Profile::take(&settings.profile, settings.keep_profile)?;
        Ok(self.profile.get_or_init(|| taken))
    }
}

impl WindowsPlatform {
    /// Gives a platform on a desktop of its own the `[browser]` settings,
    /// `settings.profile` made whole (see `Browser::settle`): `open` of a
    /// web address starts that browser there. Without them such an `open`
    /// is `unsupported`. A platform on the person's desktop keeps nothing.
    pub fn set_own_browser(&mut self, settings: &Browser) {
        if let Some(own) = &mut self.own {
            own.browser = Some(settings.clone());
        }
    }
}
