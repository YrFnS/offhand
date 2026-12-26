//! How the process that holds a yes given ahead tells the others of it.
//!
//! It serves a named pipe, one for each window. Whoever opens the pipe asks
//! Windows which process serves it, and takes what it says only when that
//! process runs the very file this one does: any program of the person's may
//! make a pipe of that name, and none but offhand makes one after a yes.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Ahead, Holds, WindowHandle};
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_OUTBOUND,
    SECURITY_IDENTIFICATION,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::HSTRING;

use crate::rights::with_rights;
use crate::window_list::image_path;

/// Who may open the pipe: the person's own programs.
const OWNER: &str = "D:P(A;;GA;;;OW)";

/// The most bytes of a yes: longer than any site.
const MOST: u32 = 4096;

/// How often, and after what pause, a pipe that serves somebody else at that
/// moment is tried again.
const TRIES: u32 = 50;
const PAUSE: Duration = Duration::from_millis(5);

/// How long the holder may take to answer: one that hangs holds nobody up.
const ANSWER: Duration = Duration::from_secs(1);

pub(crate) fn name(window: WindowHandle) -> String {
    format!(r"\\.\pipe\offhand-allow-{}", window.0)
}

fn failed(error: &windows::core::Error) -> Error {
    let why = error.message();
    Error::new(ErrorCode::Io, format!("holding the yes: {why}"))
}

/// One end of the pipe for one caller. `first` fails where there is one.
pub(crate) fn door(name: &str, first: bool) -> windows::core::Result<File> {
    let flag = if first {
        FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        FILE_FLAGS_AND_ATTRIBUTES(0)
    };
    let made = with_rights(OWNER, |attributes| {
        // SAFETY: the name ends in a zero, and it and `attributes` outlive the
        // call.
        let pipe = unsafe {
            CreateNamedPipeW(
                &HSTRING::from(name),
                PIPE_ACCESS_OUTBOUND | flag,
                PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                MOST,
                0,
                0,
                Some(attributes),
            )
        };
        if pipe.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        Ok(pipe)
    })??;
    // SAFETY: the handle is open, and nothing else owns it.
    Ok(unsafe { File::from_raw_handle(made.0) })
}

/// Tells every process that asks of the yes `ahead`, on a thread of its own,
/// while `holds` says so and this process lives. It fails when another one holds a yes to that
/// window.
pub fn hold(ahead: &Ahead, holds: Holds) -> Result<(), Error> {
    let told = ahead.told().filter(|told| told.len() <= MOST as usize);
    let told = told.ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            "this window cannot be told from another, so no yes to it can last",
        )
    })?;
    let name = name(ahead.window);
    let mut next = door(&name, true).map_err(|error| failed(&error))?;
    thread::spawn(move || {
        loop {
            // SAFETY: the pipe is open, and the call waits with no structure.
            let came = unsafe { ConnectNamedPipe(HANDLE(next.as_raw_handle()), None) };
            let here = came.is_ok()
                || came.is_err_and(|error| error.code() == ERROR_PIPE_CONNECTED.to_hresult());
            // The next one's, before this one's closes: the name never goes.
            let Ok(after) = door(&name, false) else {
                return;
            };
            let mut now = std::mem::replace(&mut next, after);
            if here && holds.now() {
                // What was written stays for the caller to read. One that left
                // asked for nothing.
                _ = now.write_all(told.as_bytes());
            }
        }
    });
    Ok(())
}

/// The yes another process of this program holds for `window`.
pub(crate) fn held(window: WindowHandle) -> Option<Ahead> {
    let pipe = opened(&name(window))?;
    let mut server = 0;
    // SAFETY: the pipe is open, and the pointer is to `server`, which the call
    // fills.
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &raw mut server) }.ok()?;
    if !same_file(server) {
        return None;
    }
    let (says, hears) = mpsc::channel();
    thread::spawn(move || {
        let mut told = String::new();
        let read = pipe.take(MOST.into()).read_to_string(&mut told);
        // Nobody hears it who waited too long.
        _ = says.send(read.map(|_| told));
    });
    let told = hears.recv_timeout(ANSWER).ok()?.ok()?;
    Ahead::read(window, &told)
}

/// The caller's end. The server learns who asks, and can do nothing as them.
fn opened(name: &str) -> Option<File> {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .security_qos_flags(SECURITY_IDENTIFICATION.0);
    for _ in 0..TRIES {
        match options.open(name) {
            Ok(pipe) => return Some(pipe),
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => {
                thread::sleep(PAUSE);
            }
            Err(_) => return None,
        }
    }
    None
}

/// Whether `process` runs the file that this one runs.
fn same_file(process: u32) -> bool {
    // SAFETY: the call takes no pointer; an id that names no process fails.
    let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) };
    let Ok(handle) = opened else {
        return false;
    };
    let theirs = image_path(handle);
    // SAFETY: `handle` came from `OpenProcess` above and is closed once.
    _ = unsafe { CloseHandle(handle) };
    // SAFETY: the call takes nothing, and its handle needs no closing.
    let own = image_path(unsafe { GetCurrentProcess() });
    let both = own.zip(theirs);
    both.is_some_and(|(own, theirs)| own.to_lowercase() == theirs.to_lowercase())
}
