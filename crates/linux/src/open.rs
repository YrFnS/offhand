//! `open` on Linux: an app by its name, a folder or an address, started as
//! the desktop's own menu and file manager would start them, and with no
//! helper program and no shell between.
//!
//! It takes two steps, so that the first is tested with nothing started:
//! `resolve` finds the program and its arguments, and `launch` starts it.
//! An app is a `.desktop` entry that the desktop lists (`installed`), picked
//! by its whole `Name`; a folder and an address go to the entry that
//! `mimeapps.list` sets for `inode/directory` or for the address's scheme
//! (`mimeapps`). `xdg-open` is not used: it is a shell script, and offhand
//! runs no helper program. The program is the entry's `Exec` line, read without a
//! shell (`exec`), and the folder's path or the address is one argument of
//! it, as the line's own `%f` or `%u` asks: what the caller wrote is never
//! read as a command. What the files say is data: their keys are read,
//! and nothing in them is followed but the command line the entry names.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::config::Apps;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{OpenTarget, pick};
use offhand_core::text::printable;

use crate::exec::{self, Fill, Takes};
use crate::installed::{self, Found};
use crate::xdg::Places;
use crate::{desktop_entry, mimeapps};

mod kept;
#[cfg(test)]
mod kept_tests;

/// How long a program that was started is watched for a failure. One that
/// cannot run here, for want of a library or a display, mostly ends within
/// it. An app mostly takes longer to show its window, so the line loses
/// little by it.
// shortcut: a constant, and a program that fails later is told as opened;
// make it a setting when one is met that needs longer.
const ENDS_AT_ONCE: Duration = Duration::from_millis(200);

/// A program to start, found and not started yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Launch {
    /// The whole path of the file to run.
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<String>,
    /// The folder it runs in, when its entry names one.
    pub(crate) folder: Option<PathBuf>,
}

/// A variable of the environment a program is started with, and what it holds
/// there, or None for one that is taken away.
pub(crate) type Variable = (&'static str, Option<OsString>);

/// A program that `launch` started.
#[derive(Debug)]
pub(crate) struct Started {
    pub(crate) id: u32,
    /// Its path, as an error shows it.
    program: String,
    /// How it ended, once it has.
    ended: Receiver<ExitStatus>,
}

/// Opens what `target` names, or fails. `names` is how many app names an
/// error may list, and `apps` the settings that keep some of them out. All of
/// it is given `timeout`: a folder on a computer that does not answer can hold
/// any read of a file.
pub(crate) fn open(
    target: &OpenTarget,
    names: usize,
    apps: &Apps,
    timeout: Duration,
) -> Result<(), Error> {
    let places = Places {
        apps: apps.clone(),
        ..Places::from_env()
    };
    open_in(places, target, names, timeout)
}

/// `open`, with the desktop's files read from `places`.
pub(crate) fn open_in(
    places: Places,
    target: &OpenTarget,
    names: usize,
    timeout: Duration,
) -> Result<(), Error> {
    let (target, asked) = (target.clone(), Instant::now());
    let find = move || resolve(&target, names, &places);
    let started = in_time(timeout, find, |found| launch(found, &[]))?;
    let left = timeout.saturating_sub(asked.elapsed());
    started.runs(left.min(ENDS_AT_ONCE))
}

/// Starts with `start` what `find` finds within `timeout`. What is found
/// later is not started: the search and the end of the wait each go for
/// `over`, and only the first to take it goes on. A start that was just
/// begun when the time was up is waited for as long again, so that the line
/// tells what became of it.
pub(crate) fn in_time<T: Send + 'static>(
    timeout: Duration,
    find: impl FnOnce() -> Result<Launch, Error> + Send + 'static,
    start: impl FnOnce(&Launch) -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let over = Arc::new(AtomicBool::new(false));
    let first = Arc::clone(&over);
    let (sender, receiver) = mpsc::channel();
    // shortcut: a thread whose read never returns stays until offhand ends.
    thread::spawn(move || {
        let found = find();
        if found.is_ok() && first.swap(true, Ordering::AcqRel) {
            return;
        }
        // The receiver is gone once the waits below have timed out.
        _ = sender.send(found.and_then(|found| start(&found)));
    });
    if let Ok(answer) = receiver.recv_timeout(timeout) {
        return answer;
    }
    let waited = timeout.as_millis();
    if !over.swap(true, Ordering::AcqRel) {
        return Err(Error::new(
            ErrorCode::Io,
            format!(
                "the files that say which app opens it gave no answer within {waited} ms, so \
                 offhand stopped waiting and started nothing"
            ),
        ));
    }
    receiver.recv_timeout(timeout).unwrap_or_else(|_| {
        Err(Error::new(
            ErrorCode::Io,
            format!(
                "Linux was told to start the app and did not say within {waited} ms that it \
                 had; the app may still open, so look for its window before you try again"
            ),
        ))
    })
}

/// Finds what is to be started for `target`. It starts nothing: it looks at
/// the one path a folder names, and reads the `.desktop` and
/// `mimeapps.list` files of `places`. Of app names, an error lists `names`
/// at most.
pub(crate) fn resolve(target: &OpenTarget, names: usize, places: &Places) -> Result<Launch, Error> {
    let apps = installed::all(places);
    match target {
        OpenTarget::Address(address) => {
            let address = address_of(address)?;
            let scheme = address.split_once(':').map_or("", |(scheme, _)| scheme);
            let kind = format!("x-scheme-handler/{}", scheme.to_ascii_lowercase());
            let (id, found) = handler(places, &apps, &kind)?;
            kept::given(places, id, found, &address)?;
            build(places, id, found, Some((&address, Takes::Addresses)))
        }
        OpenTarget::Folder(path) => {
            folder(path)?;
            let (id, found) = handler(places, &apps, "inode/directory")?;
            kept::given(places, id, found, path)?;
            build(places, id, found, Some((path, Takes::Files)))
        }
        OpenTarget::App(name) => {
            let listed: Vec<(&String, &Found)> = apps
                .iter()
                .filter(|(_, found)| found.entry.listed(places))
                .collect();
            let listed = kept::among(places, listed, name)?;
            let shown: Vec<&str> = listed
                .iter()
                .map(|(_, found)| found.entry.name.as_str())
                .collect();
            let (id, found) = listed[pick(&shown, name, names)?];
            build(places, id, found, None)
        }
    }
}

/// The address, as core reads it, or why it is not one to open.
fn address_of(address: &str) -> Result<String, Error> {
    // `OpenTarget::of` makes no `file:` or `shell:` address, and one that
    // was made another way gets no further than here.
    let scheme = address.split_once(':').map_or("", |(scheme, _)| scheme);
    if let Some(refused) = OpenTarget::never_opened(scheme.trim()) {
        return Err(refused);
    }
    // The handler is given only what core reads as an address, character
    // for character, so it never starts with a `-` an option would.
    match OpenTarget::of(address)? {
        OpenTarget::Address(read) => Ok(read),
        OpenTarget::Folder(_) | OpenTarget::App(_) => Err(Error::new(
            ErrorCode::InvalidCommand,
            format!("`{}` is not written as an address", printable(address)),
        )),
    }
}

/// Fails unless `text` is the whole path of a folder that is there. A whole
/// path starts with `/`, so its app never reads it as an option.
fn folder(text: &str) -> Result<(), Error> {
    let shown = printable(text);
    if !Path::new(text).is_absolute() {
        return Err(Error::new(
            ErrorCode::InvalidCommand,
            format!("`{shown}` is not a whole path; name the folder from `/`, as in /home"),
        ));
    }
    match fs::metadata(text) {
        Ok(found) if found.is_dir() => Ok(()),
        Ok(_) => Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "`{shown}` is a file; `open` opens a folder by its path, and no document or \
                 program"
            ),
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(Error::new(
            ErrorCode::InvalidCommand,
            format!("no folder is at `{shown}`"),
        )),
        Err(error) => Err(Error::new(
            ErrorCode::Io,
            format!("Linux could not look at `{shown}`: {error}"),
        )),
    }
}

/// The entry the desktop has for `kind`, or `unsupported` naming it.
fn handler<'a>(
    places: &Places,
    apps: &'a std::collections::BTreeMap<String, Found>,
    kind: &str,
) -> Result<(&'a String, &'a Found), Error> {
    let id = mimeapps::handler(places, apps, kind);
    id.and_then(|id| apps.get_key_value(&id)).ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "no app is set to open `{kind}`: no `mimeapps.list` sets one and no installed \
                 `.desktop` entry names it in its `MimeType`"
            ),
        )
    })
}

/// The program that `found`'s entry, `id`, starts, with `given` (a path or
/// an address, and what it is) as its one file or address, or why it
/// cannot be started from here. The program is found as `TryExec` is
/// (`desktop_entry::program`): by its whole path, or by its name in the
/// folders of `places.path`, and never from the folder offhand runs in.
fn build(
    places: &Places,
    id: &str,
    found: &Found,
    given: Option<(&str, Takes)>,
) -> Result<Launch, Error> {
    let entry = &found.entry;
    let refused = |code: ErrorCode, why: &str| {
        Err(Error::new(
            code,
            format!(
                "the app `{}` ({}) {why}",
                printable(&entry.name),
                printable(id)
            ),
        ))
    };
    let unsupported = |why: &str| refused(ErrorCode::Unsupported, why);
    if entry.terminal {
        return unsupported("runs in a terminal, which offhand does not open");
    }
    let Some(line) = &entry.exec else {
        return if entry.dbus_activatable {
            unsupported("is started over D-Bus only, which offhand does not do yet")
        } else {
            unsupported("names no program to start")
        };
    };
    let words = match exec::split(line) {
        Ok(words) => words,
        Err(why) => return unsupported(&format!("has a command line offhand cannot read: {why}")),
    };
    match (given, exec::taken(&words)) {
        (Some(_), None) => return unsupported("takes no folder or address"),
        (Some((_, Takes::Addresses)), Some(Takes::Files)) => {
            return unsupported("takes the paths of files and no address");
        }
        (Some((_, Takes::Files | Takes::Addresses)), Some(_)) | (None, _) => {}
    }
    let location = found.file.to_string_lossy();
    let fill = Fill {
        given: given.map(|(given, _)| given),
        name: &entry.name,
        icon: entry.icon.as_deref(),
        location: &location,
    };
    let mut args = exec::expand(&words, &fill).into_iter();
    let named = args.next().unwrap_or_default();
    let whole = Path::new(&named).is_absolute();
    if !whole && named.contains('/') {
        return unsupported(&format!(
            "names its program by a path that is not whole (`{}`), which would be read from \
             wherever offhand happens to run",
            printable(&named)
        ));
    }
    let Some(program) = desktop_entry::program(&named, places) else {
        let place = if whole {
            "at that path"
        } else {
            "in a folder of `PATH` that is named by a whole path"
        };
        return refused(
            ErrorCode::Io,
            &format!(
                "names the program `{}`, and no file that can be run is {place}",
                printable(&named)
            ),
        );
    };
    let folder = entry.path.as_deref().filter(|path| !path.is_empty());
    Ok(Launch {
        program,
        args: args.collect(),
        folder: folder.map(PathBuf::from),
    })
}

/// Starts `launch` as a program of its own: in a process group of its own,
/// so a stop sent to offhand's group does not reach it, with nothing to
/// read and nowhere to write. No shell reads its words. A thread waits for
/// it to end, so that it leaves no zombie behind. Its environment is the one
/// offhand runs in, but for `variables`.
pub(crate) fn launch(launch: &Launch, variables: &[Variable]) -> Result<Started, Error> {
    let mut command = Command::new(&launch.program);
    command
        .args(&launch.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    if let Some(folder) = &launch.folder {
        command.current_dir(folder);
    }
    for (name, value) in variables {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    let program = printable(&launch.program.to_string_lossy());
    let mut child = command.spawn().map_err(|error| {
        Error::new(
            ErrorCode::Io,
            format!("Linux could not start `{program}`: {error}"),
        )
    })?;
    let id = child.id();
    let (sender, ended) = mpsc::channel();
    // Nobody listens to a program that ends later than `runs` looks.
    thread::spawn(move || child.wait().map(|status| sender.send(status)));
    Ok(Started { id, program, ended })
}

impl Started {
    /// Fails when the program ends within `watched` with a failure: a
    /// status that is not 0, or a signal. One that ends with 0 is no
    /// failure: a second start of an app hands what it was given to the
    /// copy that runs, and ends.
    pub(crate) fn runs(&self, watched: Duration) -> Result<(), Error> {
        match self.ended.recv_timeout(watched) {
            Ok(status) if !status.success() => Err(Error::new(
                ErrorCode::Io,
                format!(
                    "`{}` was started and ended at once with a failure ({status})",
                    self.program
                ),
            )),
            Ok(_) | Err(_) => Ok(()),
        }
    }
}
