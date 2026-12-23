//! How an app is started on the desktop: suspended, put in its job, and
//! only then let go.

use std::time::Duration;

use offhand_core::error::Error;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::AssignProcessToJobObject;
use windows::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateProcessW, PROCESS_INFORMATION, ResumeThread, STARTUPINFOW,
    TerminateProcess, WaitForInputIdle,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use super::{OwnDesktop, failed, job};

/// Lets a process that was made suspended run, or says why it must be
/// ended, having run nothing. `joined` is what putting it in the job
/// answered: a process that is in no job is not let go, since nothing would
/// end it. `resume` lets its thread go and gives what `ResumeThread` gives,
/// which is `u32::MAX` when Windows could not.
pub(crate) fn let_go(
    joined: windows::core::Result<()>,
    resume: impl FnOnce() -> u32,
) -> Result<(), Error> {
    joined.map_err(|error| failed("put the app in a job, so it was not started,", &error))?;
    if resume() == u32::MAX {
        let error = windows::core::Error::from_thread();
        return Err(failed("let the app run, so it was ended,", &error));
    }
    Ok(())
}

impl OwnDesktop {
    /// Starts the program at `path` on this desktop, inside a job, with
    /// `arguments` after its own path on its command line, and gives its
    /// first window `wait` to come. Nothing is searched for and no shell
    /// reads the line: Windows runs the file at `path` or nothing.
    ///
    /// The process starts suspended and runs only once it is in the job. If
    /// it cannot be put there, or cannot be let go, it is ended, having run
    /// nothing (see `let_go`).
    // shortcut: the app starts in the folder offhand runs in, not the one
    // its Start menu entry names; read that folder when an app needs it.
    pub(crate) fn start(&self, path: &str, arguments: &str, wait: Duration) -> Result<(), Error> {
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        let mut line = wide(format!("\"{path}\" {arguments}").trim_end());
        let mut desktop = wide(&self.name);
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            ..Default::default()
        };
        let mut made = PROCESS_INFORMATION::default();
        // SAFETY: the path, the command line and the desktop's name each end
        // in a zero and outlive the call, which may write to the command
        // line and to `made`; `startup` says its own size. The process
        // inherits no handle.
        unsafe {
            CreateProcessW(
                &HSTRING::from(path),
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
        .map_err(|error| failed("start the app", &error))?;
        let begun = self.job_for(made.hProcess).and_then(|job| {
            // SAFETY: both handles came from `CreateProcessW` just above and
            // are open, as the job is; the process has not run yet.
            let joined = unsafe { AssignProcessToJobObject(job, made.hProcess) };
            // SAFETY: as above; the call lets the process's one thread go.
            let_go(joined, || unsafe { ResumeThread(made.hThread) })
        });
        // SAFETY: as above. A process that runs has its first window waited
        // for, however that wait ends; one that does not is ended.
        unsafe {
            if begun.is_ok() {
                let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
                WaitForInputIdle(made.hProcess, millis);
            } else {
                _ = TerminateProcess(made.hProcess, 1);
            }
            _ = CloseHandle(made.hThread);
            _ = CloseHandle(made.hProcess);
        }
        if begun.is_ok() {
            self.opened.begun(path, made.dwProcessId);
        }
        begun
    }

    /// The job for the process behind `process`, which has not run yet: the
    /// desktop's, or a new one for a packaged app (see `job`).
    fn job_for(&self, process: HANDLE) -> Result<HANDLE, Error> {
        if !job::packaged(process) {
            return Ok(*self.job);
        }
        let mut apart = self.apart.borrow_mut();
        let made = job::make(&job::apart(&self.name, apart.len() + 1))?;
        let job = *made;
        apart.push(made);
        Ok(job)
    }
}
