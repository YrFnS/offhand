//! The jobs that hold the apps of the agent's own desktop, and how one
//! offhand asks for those of another.
//!
//! A process started on such a desktop is put in a job before it runs. No
//! process leaves a job, those it starts are in it too, and Windows ends
//! them all when the job's last handle closes. So a process in one of these
//! jobs was started on the own desktop of an offhand that still runs, or by
//! an app that was, whether it has a window or not.
//!
//! A classic app is in the one job of its desktop. A packaged app gets a job
//! for that start alone: Windows makes such a process in a job that every
//! process of its package shares, the person's too, and it then joins only
//! a job that holds nothing yet, which goes inside that shared one. Seen
//! with Paint: "Access is denied" from a job that held Character Map, and a
//! job of its own took it each time. A Paint in no job of ours ran on when
//! those jobs were ended.
//!
//! A job has a name, so that another offhand can ask whether a process is in
//! it: the name of its desktop, and for a packaged app that name with `-1`,
//! `-2` and so on after it. Whoever opens it by its name may ask, and may
//! neither put a process in it nor end it. The one who asks has a handle for
//! that moment, and an offhand killed in it has its apps ended a moment
//! later.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::{
    APPMODEL_ERROR_NO_PACKAGE, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HLOCAL, LPARAM,
    LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::Packaging::Appx::GetPackageFullName;
use windows::Win32::System::JobObjects::{
    CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, OpenJobObjectW,
    SetInformationJobObject,
};
use windows::Win32::System::StationsAndDesktops::{EnumDesktopsW, GetProcessWindowStation};
use windows::core::{BOOL, HSTRING, Owned, PCWSTR, w};

use super::failed;

/// How the name of every desktop offhand makes begins.
pub(super) const PREFIX: &str = "offhand-";

/// The right to ask a job what it holds (`JOB_OBJECT_QUERY`).
const ASK: u32 = 4;

/// Who may open a job by its name: its owner, and only to `ASK`. The handle
/// that comes with making it has every right whatever this says.
const OWNER_ASKS: PCWSTR = w!("D:P(A;;0x4;;;OW)");

/// The name of the job of the packaged app that was started as number
/// `start`, from 1, on the desktop called `desktop`.
pub(super) fn apart(desktop: &str, start: usize) -> String {
    format!("{desktop}-{start}")
}

/// Makes the job called `name`, which ends what it holds when its last
/// handle closes. It fails when there is one of that name: it would be
/// another program's, which could hold on to it.
pub(super) fn make(name: &str) -> Result<Owned<HANDLE>, Error> {
    let said = |error| failed("make a job", &error);
    let mut rights = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the text is a literal that ends in a zero, and the pointer is
    // to `rights`, which the call fills.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            OWNER_ASKS,
            SDDL_REVISION_1,
            &raw mut rights,
            None,
        )
    }
    .map_err(said)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: rights.0,
        bInheritHandle: false.into(),
    };
    // SAFETY: `attributes` says its own size and holds the descriptor made
    // above; it and the name, which ends in a zero, outlive the call. The
    // handle is this function's own to close. The second call reads what
    // the first one left, and the third frees the descriptor once, as the
    // call that made it asks.
    let (job, left) = unsafe {
        let made = CreateJobObjectW(Some(&raw const attributes), &HSTRING::from(name));
        let left = GetLastError();
        _ = LocalFree(Some(HLOCAL(rights.0)));
        (Owned::new(made.map_err(said)?), left)
    };
    if left == ERROR_ALREADY_EXISTS {
        return Err(Error::new(
            ErrorCode::Io,
            format!(
                "another program has a job called `{name}`, the name of one of the agent's own \
                 desktop, so nothing is started in it"
            ),
        ));
    }
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: the job is open, and the pointer and the size are those of
    // `limits`, which is the structure this class of information takes.
    unsafe {
        SetInformationJobObject(
            *job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    }
    .map_err(|error| failed("set up a job", &error))?;
    Ok(job)
}

/// The job called `name`, opened to `ASK`, when there is one.
pub(super) fn open(name: &str) -> Option<Owned<HANDLE>> {
    // SAFETY: the name ends in a zero and outlives the call, and the handle
    // it gives is closed once, by what holds it from here on.
    unsafe {
        OpenJobObjectW(ASK, false, &HSTRING::from(name))
            .ok()
            .map(|job| Owned::new(job))
    }
}

/// Whether `job` holds the open process behind `process`.
pub(super) fn holds(job: HANDLE, process: HANDLE) -> bool {
    let mut held = BOOL::default();
    // SAFETY: both handles are open, and the pointer is to `held`.
    let asked = unsafe { IsProcessInJob(process, Some(job), &raw mut held) };
    asked.is_ok() && held.as_bool()
}

/// Whether the open process behind `process` is one of a package. One that
/// Windows will not say it of is taken for one: a job of its own suits any.
pub(super) fn packaged(process: HANDLE) -> bool {
    let mut units = 0_u32;
    // SAFETY: the handle is open, and with no room given the call writes
    // only how much it needs, into `units`.
    let said = unsafe { GetPackageFullName(process, &raw mut units, None) };
    said != APPMODEL_ERROR_NO_PACKAGE
}

/// The jobs of every desktop an offhand of this session has now, this
/// one's too, each opened to `ASK`.
pub(crate) struct Agents(pub(super) Vec<Owned<HANDLE>>);

impl Agents {
    pub(crate) fn find() -> Result<Self, Error> {
        let mut jobs = Vec::new();
        for desktop in desktops()? {
            jobs.extend(open(&desktop));
            jobs.extend((1..).map_while(|start| open(&apart(&desktop, start))));
        }
        Ok(Self(jobs))
    }

    /// Whether one of them holds the open process behind `process`.
    pub(crate) fn hold(&self, process: HANDLE) -> bool {
        self.0.iter().any(|job| holds(**job, process))
    }
}

/// The name of every desktop of this window station that is called as
/// offhand calls its own.
fn desktops() -> Result<Vec<String>, Error> {
    unsafe extern "system" fn note(name: PCWSTR, names: LPARAM) -> BOOL {
        // SAFETY: `names` is the pointer `desktops` gave the call below, to
        // a vector that outlives it and that nothing else touches, and
        // Windows gives a name that ends in a zero.
        unsafe {
            let names = &mut *(names.0 as *mut Vec<String>);
            names.extend(name.to_string().ok());
        }
        true.into()
    }
    let mut names: Vec<String> = Vec::new();
    // SAFETY: the first call takes no argument, and its handle is the
    // process's own. `note` is called only during the second, with the
    // pointer to `names` given here.
    unsafe {
        GetProcessWindowStation().and_then(|station| {
            EnumDesktopsW(Some(station), Some(note), LPARAM(&raw mut names as isize))
        })
    }
    .map_err(|error| failed("list the desktops", &error))?;
    names.retain(|name| name.starts_with(PREFIX));
    Ok(names)
}
