//! The files of the list: how one is made, and patience with a program that
//! has one open for a moment, as a virus scanner does.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::error::{Error, ErrorCode};

/// How long a file that fails is tried again, and how long after each try.
const MOMENT: Duration = Duration::from_millis(10);
pub(super) const PAUSE: Duration = Duration::from_millis(2);

/// The folder of a list, and how a file is made in it.
#[derive(Debug, Clone)]
pub struct Files {
    folder: PathBuf,
    made: OpenOptions,
}

impl Files {
    /// `folder` is there. `made` holds only what the system needs to be told
    /// so that a new file is the person's own, since core knows no system.
    pub const fn new(folder: PathBuf, made: OpenOptions) -> Self {
        Self { folder, made }
    }

    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// The lock file `path`, made when it is not there. It is never written.
    pub(super) fn lock(&self, path: &Path) -> io::Result<File> {
        let mut options = self.made.clone();
        options.read(true).write(true).create(true).truncate(false);
        patiently(|| options.open(path))
    }

    /// Makes the file `path` hold `text` and nothing else.
    pub(super) fn write(&self, path: &Path, text: &[u8], until: Instant) -> io::Result<()> {
        let mut options = self.made.clone();
        options.write(true).create(true).truncate(true);
        patiently_until(until, || options.open(path)?.write_all(text))
    }
}

/// When the usual patience with a file that fails now ends.
pub(super) fn a_moment() -> Instant {
    Instant::now() + MOMENT
}

/// `run`, again after a pause when it fails, unless it fails because the
/// file is not there.
pub(super) fn patiently<T>(run: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    patiently_until(a_moment(), run)
}

/// `patiently`, until `until`.
pub(super) fn patiently_until<T>(
    until: Instant,
    mut run: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    loop {
        match run() {
            Err(error) if error.kind() != io::ErrorKind::NotFound && Instant::now() < until => {
                sleep(PAUSE);
            }
            done => return done,
        }
    }
}

/// Removes `path`; one that is not there is removed already.
pub(super) fn remove(path: &Path) -> io::Result<()> {
    match patiently(|| std::fs::remove_file(path)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// The error of a file of the list that failed.
pub(super) fn failed(what: &str, path: &Path, error: &io::Error) -> Error {
    Error::new(ErrorCode::Io, format!("{what} {}: {error}", path.display()))
}
