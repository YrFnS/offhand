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

/// The most bytes of one `.desktop` file that are read. Real ones are a
/// few kilobytes; one longer than this is read up to here.
// shortcut: a constant, not a setting, until a real entry comes near it.
const ENTRY_BYTES: u64 = 256 * 1024;

/// How deep below an `applications` folder files are looked for, so a
/// link that loops ends.
const DEPTH: usize = 6;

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
/// with the file that counts for it. A file that cannot be read is left
/// out, and a folder that is not there holds nothing.
pub(crate) fn all(places: &Places) -> BTreeMap<String, Found> {
    let mut found = BTreeMap::new();
    for (level, data) in places.data.iter().enumerate() {
        let mut files = Vec::new();
        walk(&data.join("applications"), "", 0, &mut files);
        for (id, file) in files {
            if found.contains_key(&id) {
                continue;
            }
            if let Some(text) = read(&file) {
                let entry = Entry::parse(&text);
                found.insert(id, Found { level, file, entry });
            }
        }
    }
    found
}

/// The `.desktop` files under `folder`, each with its id, which starts
/// with `prefix`.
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
            if depth < DEPTH {
                walk(&path, &format!("{prefix}{name}-"), depth + 1, files);
            }
        } else if name.ends_with(".desktop") {
            files.push((format!("{prefix}{name}"), path));
        }
    }
}

/// The text of `file`, or nothing when it is not a file of UTF-8 text.
fn read(file: &Path) -> Option<String> {
    let opened = fs::File::open(file).ok()?;
    let mut bytes = Vec::new();
    opened.take(ENTRY_BYTES).read_to_end(&mut bytes).ok()?;
    String::from_utf8(bytes).ok()
}
