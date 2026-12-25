//! The browser of the agent's own desktop: started there on a profile
//! folder of offhand's own, for `open` of a web address and for `open` of
//! a browser by its name.
//!
//! The shell is not asked: it would show the address in the person's
//! browser, on their desktop. For an address the browser is the first of
//! the Start menu entries the `browser.apps` setting names that this
//! computer has, found as `open` finds an app. What is started is that
//! entry's program file with a command line offhand writes whole: the
//! profile folder, the flags that keep the profile without an account, the
//! file's own flags, and the address, which is one `OpenTarget::of` read as
//! an `http` or `https` address and so holds no space, no quote and no `\`.
//! A browser opened by its name is started the same way with no address:
//! what its Start menu entry would pass it, and the person's own profile
//! with it, is left out.
//!
//! Which programs. Only a program whose file is one of `BROWSERS` is
//! started so, whatever the config file calls a browser: those are known to
//! keep all they store in the folder they are told, and one instance for
//! each such folder. This is a safety rule and no setting.
//!
//! The profile folder is never the person's (see `profile`). One session
//! has a folder at a time, the one that is kept or an empty spare, and one
//! browser runs on it: the first this desktop started.
//! A start that leaves nothing in the folder is not trusted to run on it,
//! and every app of this desktop is ended.
//!
//! A browser that already runs outside this desktop. One on the own desktop
//! of another agent does not count, as for any app (see `own_open::beside`):
//! it runs on another folder, since one session has a folder at a time. An
//! app that runs elsewhere is refused here, since a second start may hand
//! over to the first (see `own_open`). A Chromium-family browser keeps
//! one instance for each profile folder and hands over only to the one on
//! the same folder: with Edge open on the person's desktop on one profile,
//! Edge started here on another showed its page here, none of its windows
//! was among the person's, and the person's Edge kept its one window, that
//! window's title and its place (3 runs on Windows 11, Edge 159). So the
//! browser is started beside one that runs elsewhere when two things are
//! seen, and refused as any app is when either is not:
//! - a process of that program elsewhere has a message-only window of the
//!   class Chromium's one-instance-per-folder rule answers on.
//! - no such window on the person's desktop is named for offhand's profile
//!   folder, which is how Chromium finds the instance to hand over to.
//!
//! Of a window of the person's desktop this reads its class, by asking for
//! windows of that class, and the id of the process that made it.
//!
//! Known limits, beside those of `own_open`:
//! - A Start menu entry that starts a browser through another program
//!   file, as an installed web app's does, is started as any app is.
//! - A page can ask the browser for an address of another scheme, which
//!   the browser would hand to an app of the person's. Whether it asks in
//!   its own window first was not run here, and nothing here refuses the
//!   press that would answer yes.
//! - A session that finds the first folder held is a stranger to the sites
//!   that another signed in to there, and so is one that opens its browser
//!   before the session it follows has ended. The answer to its first `open`
//!   says so (see `Profile::stands_in`).

use std::path::Path;
use std::time::Duration;

use offhand_core::config::{Browser, PROFILE_FLAG};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::OpenTarget;
use offhand_core::text::printable;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, HWND_MESSAGE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::OwnDesktop;
use crate::apps_kept;
use crate::open::on_shell_thread;
use crate::own_open::{self, Entry, beside};
use crate::platform::WindowsPlatform;

/// The class of the message-only window a Chromium-family browser answers
/// a second start on: one for each profile folder, named for that folder.
const INSTANCE_CLASS: PCWSTR = w!("Chrome_MessageWindow");

/// The program files that are started on a profile folder of offhand's
/// own: Chromium-family browsers, which keep all they store in the folder
/// `--user-data-dir` names and one instance for each such folder. Any app
/// that embeds Chromium has a window of `INSTANCE_CLASS`, so that window
/// alone does not show a browser. Not a setting: the agent can write the
/// config file. Add a program only once it was seen to keep both rules.
pub(crate) const BROWSERS: [&str; 1] = ["msedge.exe"];

/// How long a browser that was started is given to write to its profile
/// folder before it is taken to run on another (see `Profile::used`).
const USED: Duration = Duration::from_secs(10);

fn unsupported(message: String) -> Error {
    Error::new(ErrorCode::Unsupported, message)
}

/// Whether the program file at `path` is one of `BROWSERS`.
pub(crate) fn is_browser(path: &str) -> bool {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    BROWSERS
        .iter()
        .any(|known| file.eq_ignore_ascii_case(known))
}

/// `refused` for a program that is not one of `BROWSERS`.
pub(crate) fn known(program: &str) -> Result<(), Error> {
    if is_browser(program) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` is not a browser offhand starts on a profile folder of its own: those are {}, \
             which keep one instance for each profile folder. An entry of browser.apps that \
             starts another program shows no address; nothing was started",
            printable(program),
            BROWSERS.join(", ")
        ),
    ))
}

/// The `[browser]` settings `own` was given.
fn settings(own: &OwnDesktop) -> Result<&Browser, Error> {
    own.browser.as_ref().ok_or_else(|| {
        unsupported(
            "this desktop of the agent's own was given no browser settings, so it starts no \
             browser; nothing was opened"
                .to_owned(),
        )
    })
}

/// Shows `address` in the browser of `own`, started there, or fails having
/// started nothing. `names` and `timeout` are as for `own_open::open`. The
/// browser is the one this desktop has started already, or else the first
/// `browser.apps` names.
pub(crate) fn open(
    own: &OwnDesktop,
    address: &str,
    names: usize,
    timeout: Duration,
) -> Result<(), Error> {
    let address = web_address(address)?;
    let settings = settings(own)?;
    let program = match own.browser_program.get() {
        Some(started) => started.clone(),
        None => {
            let (apps, kept) = (settings.apps.clone(), own.apps.clone());
            on_shell_thread(timeout, move || {
                let installed = apps_kept::installed(&kept, "")?;
                let read = |name: &str| own_open::entry_among(&installed, name, names);
                let program = first_program(&apps, read);
                if kept.any() {
                    let why = "the [apps] settings keep apps from the agent";
                    return program.map_err(|error| error.context(why));
                }
                program
            })?
        }
    };
    start(own, settings, &program, Some(&address), timeout)
}

/// Starts the browser at `program`, one of `BROWSERS` that `open` was
/// asked for by its name, on `own` with no address.
pub(crate) fn open_named(own: &OwnDesktop, program: &str, timeout: Duration) -> Result<(), Error> {
    start(own, settings(own)?, program, None, timeout)
}

/// Starts `program` on `own` and on offhand's profile folder, with
/// `address` when there is one, or fails having left nothing running that
/// it started.
fn start(
    own: &OwnDesktop,
    settings: &Browser,
    program: &str,
    address: Option<&str>,
    timeout: Duration,
) -> Result<(), Error> {
    known(program)?;
    let profile = own.profile(settings, program)?;
    if let Some(first) =
        (own.browser_program.get()).filter(|first| !first.eq_ignore_ascii_case(program))
    {
        return Err(Error::new(
            ErrorCode::Refused,
            format!(
                "this session's browser is `{}`, which has offhand's profile folder, and one \
                 browser runs on a profile: `{}` was not started",
                printable(first),
                printable(program)
            ),
        ));
    }
    let others = beside::not_agents(own, program, timeout)?;
    if !others.is_empty() {
        let folder = profile.folder.clone();
        // On a thread of its own, which is on the person's desktop: a
        // message-only window is found from the desktop it is on.
        let seen = on_shell_thread(timeout, move || Ok(instances(&others, &folder)))?;
        apart(program, seen)?;
    }
    let line = arguments(&profile.folder, settings.flags(), address);
    // One of this desktop's own runs already: it was held to the folder
    // when it started, and this start hands over to it.
    if !own_open::elsewhere(program, |process| !own.holds(process))?.is_empty() {
        return own.start(program, &line, timeout);
    }
    let before = profile.listing();
    own.start(program, &line, timeout)?;
    if profile.used(&before, USED) {
        // The browser this desktop keeps to from here on.
        _ = own.browser_program.set(program.to_owned());
        return Ok(());
    }
    own.end_apps();
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` was started on the agent's own desktop and left nothing in offhand's profile \
             folder `{}` within {} seconds, so it may run on another profile, the person's own \
             among them. Every app of the agent's own desktop was ended",
            printable(program),
            printable(&profile.folder.display().to_string()),
            USED.as_secs()
        ),
    ))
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
    address: Option<&str>,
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
    if let Some(address) = address {
        // After `--` a browser reads no flag, whatever an address looks like.
        line.push_str(" -- ");
        line.push_str(address);
    }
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
/// is named `folder`, which is the path the browser was or would be told.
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

impl WindowsPlatform {
    /// Gives a platform on a desktop of its own the `[browser]` settings,
    /// `settings.profile` made whole (see `Browser::settle`): `open` of a
    /// web address, or of a browser by its name, starts that browser there
    /// on that folder. Without them such an `open` is `unsupported`. A
    /// platform on the person's desktop keeps nothing.
    pub fn set_own_browser(&mut self, settings: &Browser) {
        if let Some(own) = &mut self.own {
            own.browser = Some(settings.clone());
        }
    }
}
