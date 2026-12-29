//! The agent's own desktop: a second desktop of the person's window
//! station, where background mode runs the apps it opens. The screen shows
//! the desktop that takes input, and offhand never makes this one that
//! desktop: nothing in this crate changes the input desktop, the handle is
//! opened without the right to, and a source test fails on the name of the
//! call that would. So what happens here takes nothing from the person: not
//! the pointer, not the keyboard focus, not the window in front.
//!
//! Threads. One thread of offhand is on this desktop, with those it calls
//! an element's app from, and every other is on the desktop the process
//! started on, which is the person's.
//! - The thread that makes the platform joins this desktop before it starts
//!   UI Automation, stays for as long as the platform lives, and goes back
//!   to the desktop it came from when the platform is dropped. It is the
//!   thread that reads and acts. From the person's desktop a window here
//!   can be listed, read, acted on and captured too, while the process
//!   holds the desktop's handle, but only until the window opens a second
//!   one: with the list of a combo box open, every read of Character Map
//!   from there failed ("Malformed Cacheresponse"), 5 of 5, and the same
//!   read from a thread on this desktop gave the list.
//! - A call to an element's app is made on a thread of its own, which joins
//!   this desktop first (`until_modal`). One that waits behind a modal box,
//!   or that its app had not answered when the wait for it ended, is left:
//!   until it ends the desktop cannot be closed, so when the platform is
//!   dropped meanwhile, the desktop goes with the process.
//! - A thread Windows starts for offhand begins on the desktop the process
//!   started on, whichever thread asked for it. So the watch on the stop
//!   key (`watch`) is on the person's desktop, whose keyboard it asks
//!   about, and so are the threads `capture` and `open` work on.
//! - The question to the person is a window of the thread that asks. The
//!   platform's thread is here, where nobody would see it, so `ask` starts
//!   a thread for each question, which opens it on the person's desktop.
//! - An app is put here by naming the desktop when its process is started;
//!   a process started without the name lands on its parent's desktop.
//!
//! Every process started here is in a job that Windows ends when the job's
//! last handle closes. offhand keeps the only handle, so the apps end when
//! offhand does, however it ends: nothing keeps running unseen. By those
//! jobs another offhand tells that an app is on this desktop (see `job`).
//!
//! It is no sandbox. The apps run as the person, in their session, and
//! share its clipboard and its files.

use std::cell::{Cell, OnceCell, RefCell};
use std::iter;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Answer;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::TerminateJobObject;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEWINDOW, DESKTOP_ENUMERATE,
    DESKTOP_HOOKCONTROL, DESKTOP_READOBJECTS, GetThreadDesktop, HDESK, SetThreadDesktop,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::core::{HSTRING, Owned, PCWSTR};

use crate::platform::WindowsPlatform;
use crate::post::Pressed;

pub(crate) mod browser;
#[cfg(test)]
mod browser_tests;
pub(crate) mod job;
#[cfg(test)]
mod job_tests;
mod meanwhile;
#[cfg(test)]
mod meanwhile_tests;
mod opened;
#[cfg(test)]
mod opened_tests;
mod profile;
mod profile_files;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod profile_turn_tests;
pub(crate) mod start;
mod view;
pub(crate) use view::style as view_style;
#[cfg(test)]
mod view_tests;

/// The rights the desktop is made with, which its threads join it by.
/// Creating needs the right to make a window there, and listing its windows
/// the next two. The right to change the input desktop is not asked for.
///
/// The right to hook is for UI Automation: it reads a control of the
/// system's own from inside its app, where it gets by a hook, and without
/// the right it reads the control through the older MSAA instead. The rows
/// of a tree then come as one flat list, closed branches and all, and none
/// can be expanded (System Information, Windows 11). It is a right to this
/// one desktop and gives nothing on the person's: a hook sees the threads of
/// the desktop its caller is on, and no other.
pub(crate) const RIGHTS: u32 =
    DESKTOP_CREATEWINDOW.0 | DESKTOP_READOBJECTS.0 | DESKTOP_ENUMERATE.0 | DESKTOP_HOOKCONTROL.0;

/// How many desktops this process has made, so that each has its own name.
static MADE: AtomicU32 = AtomicU32::new(0);

/// One desktop of offhand's own and the jobs its apps run in. Dropping it
/// ends those apps and closes the desktop.
pub(crate) struct OwnDesktop {
    desktop: HDESK,
    /// The desktop's name: no other process of offhand has one of it, and
    /// neither has an earlier desktop of this process.
    name: String,
    /// The job of every app here but the packaged ones, called `name`.
    job: Owned<HANDLE>,
    /// The job of each packaged app started here, in that order (see `job`).
    apart: RefCell<Vec<Owned<HANDLE>>>,
    /// The desktop the thread that made this one was on, and goes back to.
    /// Not ours to close.
    came_from: HDESK,
    /// The window that shows this desktop to the person, when one does.
    view: Option<view::View>,
    /// The `[browser]` settings, once the platform was given them.
    browser: Option<offhand_core::config::Browser>,
    /// The setting `own_desktop.packaged_apps`, once the platform was given it.
    pub(crate) packaged: Vec<String>,
    /// The apps `open` does not start (see `apps_kept`).
    pub(crate) apps: offhand_core::config::Apps,
    /// The profile folder of this desktop's browser, once one was started.
    /// Dropped after the job was ended, which is when it may be emptied.
    profile: OnceCell<profile::Profile>,
    /// The program file of the browser that runs on that folder.
    browser_program: OnceCell<String>,
    /// What `open` started here, and by which names.
    pub(crate) opened: opened::Opened,
    /// What the caller is to be told of this desktop (see `Platform::notes`).
    notes: RefCell<Vec<String>>,
    /// The windows there were before a line acted (see `meanwhile`).
    before: RefCell<Option<meanwhile::Before>>,
    /// The window a drag's button is down in, or none (`post::drag`).
    pub(crate) dragging: Cell<Pressed>,
}

fn failed(to: &str, error: &windows::core::Error) -> Error {
    Error::new(
        ErrorCode::Io,
        format!(
            "Windows could not {to} for the agent's own desktop: {}",
            error.message()
        ),
    )
}

impl OwnDesktop {
    pub(crate) fn make() -> Result<Self, Error> {
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}{}-{made}", job::PREFIX, std::process::id());
        let job = job::make(&name)?;
        // SAFETY: the name is a string that ends in a zero and outlives the
        // call; no device, no mode and no security attributes are given,
        // which each of those arguments allows.
        let desktop = unsafe {
            CreateDesktopW(
                &HSTRING::from(name.as_str()),
                PCWSTR::null(),
                None,
                DESKTOP_CONTROL_FLAGS(0),
                RIGHTS,
                None,
            )
        }
        .map_err(|error| failed("make a desktop", &error))?;
        // SAFETY: the first call takes no argument and the second the id it
        // gave; the handle that comes back is the thread's own, which
        // nothing here closes.
        let came_from = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        // From here on dropping `own` closes the desktop, and puts this
        // thread back where it was.
        let own = Self {
            desktop,
            name,
            job,
            apart: RefCell::default(),
            came_from: came_from.unwrap_or_default(),
            view: None,
            browser: None,
            packaged: Vec::new(),
            apps: Default::default(),
            profile: OnceCell::new(),
            browser_program: OnceCell::new(),
            opened: opened::Opened::default(),
            notes: RefCell::default(),
            before: RefCell::default(),
            dragging: Cell::default(),
        };
        // SAFETY: the handle is the open one made above. Windows refuses
        // when this thread has a window or a hook on the desktop it is on.
        unsafe { SetThreadDesktop(desktop) }
            .map_err(|error| failed("put the thread that asked on the desktop made", &error))?;
        Ok(own)
    }

    /// The handle `window_list` lists this desktop's windows by.
    pub(crate) const fn handle(&self) -> HDESK {
        self.desktop
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Ends every app of this desktop now. The desktop and its jobs stay.
    pub(crate) fn end_apps(&self) {
        for job in iter::once(&self.job).chain(&*self.apart.borrow()) {
            // SAFETY: the job's handle is open for as long as `self` has it.
            _ = unsafe { TerminateJobObject(**job, 1) };
        }
    }

    /// Whether the open process behind `process` is one this desktop's jobs
    /// hold: one that `start` started, or one of those started.
    pub(crate) fn holds(&self, process: HANDLE) -> bool {
        let apart = self.apart.borrow();
        job::holds(*self.job, process) || apart.iter().any(|job| job::holds(**job, process))
    }
}

impl Drop for OwnDesktop {
    fn drop(&mut self) {
        // The watch window goes first: its thread reads these handles.
        self.view = None;
        // SAFETY: the handle is the one the thread had in `make`. The thread
        // leaves the desktop first, since Windows closes none a thread is
        // on; a thread that never joined it stays where it is.
        unsafe {
            if !self.came_from.is_invalid() {
                _ = SetThreadDesktop(self.came_from);
            }
        }
        self.end_apps();
        // SAFETY: the handle was opened in `make` and is closed here once.
        // Windows frees the desktop when the last of its apps is gone.
        _ = unsafe { CloseDesktop(self.desktop) };
    }
}

impl WindowsPlatform {
    /// A platform whose windows are those of a desktop of its own, which
    /// it makes here and closes when it is dropped: `windows` lists that
    /// desktop, `open` starts an app there, and every app started there
    /// ends with the platform. `timeout` is as for `new`.
    ///
    /// The calling thread is on that desktop from here until the platform
    /// is dropped, by that thread, which puts it back. It fails with `io`
    /// for a thread that has a window or a hook where it is.
    pub fn on_own_desktop(timeout: Duration) -> Result<Self, Error> {
        // The desktop first: the thread is on it when UI Automation starts.
        let own = OwnDesktop::make()?;
        let mut platform = Self::new(timeout)?;
        // One that fails is only slow to read a window with a long rich text.
        _ = platform.reader.read_rich_text_through_msaa();
        platform.own = Some(own);
        Ok(platform)
    }

    /// The name of the desktop of its own this platform works on, if it
    /// does: the name Windows lists that desktop under.
    pub fn own_desktop(&self) -> Option<&str> {
        self.own.as_ref().map(OwnDesktop::name)
    }

    /// The desktop whose windows `windows` lists: its own, or with none
    /// the one the calling thread is on.
    pub(crate) fn listed_desktop(&self) -> Option<HDESK> {
        self.own.as_ref().map(OwnDesktop::handle)
    }
}

/// Puts `question` to the person from a thread started for it, which is
/// on their desktop (see the module's note on threads), and waits for the
/// answer as `dialog::ask` does.
pub(crate) fn ask(question: &str, wait: Duration) -> Result<Answer, Error> {
    let question = question.to_owned();
    let asked = thread::Builder::new()
        .name("offhand question".to_owned())
        .spawn(move || crate::dialog::ask(&question, wait));
    let ended = |why: &dyn std::fmt::Display| {
        Error::new(
            ErrorCode::Io,
            format!("the thread that asks the person did not run: {why}"),
        )
    };
    asked
        .map_err(|error| ended(&error))?
        .join()
        .unwrap_or_else(|_| Err(ended(&"it ended early")))
}

/// Posts input with `post`, unless the platform is on the agent's own
/// desktop: real input goes to the desktop the person's screen shows,
/// whoever posts it, so there nothing is posted and the answer says why.
pub(crate) fn posts(on_own: bool, post: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
    if on_own {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "mouse and keyboard input reaches the person's desktop only, and this session works \
             on the agent's own",
        ));
    }
    post()
}

/// What a capture of a whole display answers on the agent's own desktop.
/// The call would give the display as the person sees it, which is their
/// desktop and not the one the session works on.
pub(crate) fn no_display() -> Error {
    Error::new(
        ErrorCode::Unsupported,
        "a display shows the person's desktop, and this session works on the agent's own, which \
         no display shows; take the picture of one of its windows instead",
    )
}
