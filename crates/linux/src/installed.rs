//! The `.desktop` files of every `applications` folder, each under its
//! desktop file id, as the Desktop Entry specification finds them ("Desktop
//! File ID"): the path below `applications` with `-` for each `/`, and of
//! two files with one id, the one in the more preferred folder counts.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::desktop_entry::Entry;
use crate::xdg::Places;

/// The most bytes a `.desktop` file may have and be read. Real ones are a
/// few kilobytes; one longer than this is not read as an entry at all,
/// because cut short it would say what its file does not.
// Fixed: it only keeps a file that is no entry out of memory, and a real one is
// far from it.
pub(crate) const ENTRY_BYTES: u64 = 256 * 1024;

/// How many folders deep below an `applications` folder files are looked
/// for.
pub(crate) const DEPTH: usize = 6;

/// One `.desktop` file that counts for its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    /// Which of `Places::data` holds it, counted from 0, the most
    /// preferred.
    pub(crate) level: usize,
    pub(crate) file: PathBuf,
    pub(crate) entry: Entry,
}

/// Every desktop file id under the `applications` folders of `places`,
/// with the file that counts for it, and a folder that is not there holds
/// nothing. A file that cannot be read as an entry (it does not open, is
/// too long or is not UTF-8) still takes its id, as an entry that says
/// nothing and so starts nothing: the copy in a more preferred folder
/// decides, and a less preferred one is never read in its place.
pub(crate) fn all(places: &Places) -> BTreeMap<String, Found> {
    let mut found = BTreeMap::new();
    for (level, data) in places.data.iter().enumerate() {
        let mut files = Vec::new();
        walk(&data.join("applications"), "", 0, &mut files);
        for (id, file) in files {
            if found.contains_key(&id) {
                continue;
            }
            let entry = read(&file).map_or_else(Entry::default, |text| Entry::parse(&text));
            found.insert(id, Found { level, file, entry });
        }
    }
    found
}

/// The `.desktop` files under `folder`, each with its id, which starts
/// with `prefix`. A link to a file is read as that file. A link to a
/// folder is not followed: one that leads back up would list every file
/// again under each name the link gives it.
fn walk(folder: &Path, prefix: &str, depth: usize, files: &mut Vec<(String, PathBuf)>) {
    let Ok(listed) = fs::read_dir(folder) else {
        return;
    };
    let mut names: Vec<_> = listed.flatten().map(|item| item.file_name()).collect();
    names.sort();
    for name in names {
        let Some(name) = name.to_str() else {
            continue;
        };
        let path = folder.join(name);
        if path.is_dir() {
            if depth < DEPTH && !path.is_symlink() {
                walk(&path, &format!("{prefix}{name}-"), depth + 1, files);
            }
        } else if name.ends_with(".desktop") {
            files.push((format!("{prefix}{name}"), path));
        }
    }
}

/// The whole text of `file`, or nothing when it does not open, is longer
/// than `ENTRY_BYTES` or is not UTF-8.
fn read(file: &Path) -> Option<String> {
    let opened = fs::File::open(file).ok()?;
    let mut bytes = Vec::new();
    // One byte more than may be there, which tells a longer file.
    let most = ENTRY_BYTES + 1;
    opened.take(most).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 == most {
        return None;
    }
    String::from_utf8(bytes).ok()
}
