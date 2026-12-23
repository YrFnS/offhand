//! What a profile folder holds beside offhand's mark: what is at its top,
//! whether a program has a file of it open, and how it is emptied. Which
//! folder that may be is for `profile` to say.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use offhand_core::config::MARK;

/// The code Windows gives for a file another process holds open unshared.
pub(super) const SHARING_VIOLATION: i32 = 32;

/// The right to delete a file (`DELETE`), which is only asked for here.
const DELETE: u32 = 0x0001_0000;

/// How long an emptied profile folder is given to let go of its files once
/// the browser was ended: its processes end a moment after their job does.
const EMPTIED: Duration = Duration::from_secs(5);

/// What the top of a profile folder holds beside the mark: each name, and
/// when it was last written.
pub(crate) type Listing = Vec<(OsString, Option<SystemTime>)>;

/// What the top of `folder` holds beside the mark. A folder that cannot
/// be read holds nothing.
pub(crate) fn listing(folder: &Path) -> Listing {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let entries = entries.flatten().filter(|entry| entry.file_name() != MARK);
    entries
        .map(|entry| {
            let written = entry.metadata().and_then(|about| about.modified()).ok();
            (entry.file_name(), written)
        })
        .collect()
}

/// Whether `folder` holds nothing beside the mark. One that cannot be read
/// to its end is an error, since it may hold something.
pub(super) fn holds_nothing(folder: &Path) -> io::Result<bool> {
    for entry in fs::read_dir(folder)? {
        if entry?.file_name() != MARK {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether something at the top of `folder` is new or was written since
/// `before` was read.
pub(crate) fn written(before: &Listing, folder: &Path) -> bool {
    (listing(folder).iter()).any(|entry| !before.contains(entry))
}

/// Whether a program has a file open at the top of `folder` beside the
/// mark, or with `below` anywhere in it. A link is not followed.
pub(super) fn open_in(folder: &Path, below: bool) -> bool {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut entries = entries.filter(|entry| entry.file_name() != MARK);
    entries.any(|entry| {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            return below && open_in(&entry.path(), true);
        }
        let mut alone = OpenOptions::new();
        let alone = alone.access_mode(DELETE).share_mode(0).open(entry.path());
        alone.is_err_and(|error| error.raw_os_error() == Some(SHARING_VIOLATION))
    })
}

/// `empty`, asked again for `EMPTIED`: a browser that is ending on `folder`
/// still has files open there.
pub(super) fn emptied(folder: &Path) -> io::Result<()> {
    let until = Instant::now() + EMPTIED;
    loop {
        let left = empty(folder);
        if left.is_ok() || Instant::now() >= until {
            return left;
        }
        sleep(Duration::from_millis(50));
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
