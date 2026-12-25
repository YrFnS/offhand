//! The app the desktop has for a kind of file or a scheme, as the XDG MIME
//! Applications Associations specification finds it: the `[Default
//! Applications]` of each `mimeapps.list` in its order, and without one the
//! most preferred app associated with the kind.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::desktop_entry::{Entry, list};
use crate::installed::Found;
use crate::xdg::Places;

/// The most bytes a `mimeapps.list` may have and be read; a longer one
/// counts as not there, because cut short it would say what its file does
/// not.
// Fixed: it only keeps a file that is no such list out of memory, and a real
// one is far from it.
pub(crate) const LIST_BYTES: u64 = 1024 * 1024;

/// The groups of one `mimeapps.list` that are read, each kind with its
/// desktop file ids in the order written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Lists {
    pub(crate) default: BTreeMap<String, Vec<String>>,
    pub(crate) added: BTreeMap<String, Vec<String>>,
    pub(crate) removed: BTreeMap<String, Vec<String>>,
}

impl Lists {
    /// The groups `text` holds. Of a key written twice in one group, the
    /// first counts; keys outside the three groups are passed over.
    pub(crate) fn parse(text: &str) -> Self {
        let mut lists = Self::default();
        let mut group = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(header) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                group = match header {
                    "Default Applications" => Some(&mut lists.default),
                    "Added Associations" => Some(&mut lists.added),
                    "Removed Associations" => Some(&mut lists.removed),
                    _ => None,
                };
                continue;
            }
            if let (Some(map), Some((kind, ids))) = (group.as_mut(), line.split_once('=')) {
                map.entry(kind.trim().to_owned())
                    .or_insert_with(|| list(ids.trim()));
            }
        }
        lists
    }
}

/// Where a `mimeapps.list` stands among the places it is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Level {
    file: PathBuf,
    /// Only `[Default Applications]` counts in a file for one desktop.
    one_desktop: bool,
    /// For a file in an `applications` folder, which of `Places::data`
    /// that folder is in.
    data: Option<usize>,
}

/// Every `mimeapps.list` in the order the specification reads them: each
/// config folder and then each `applications` folder, most preferred first,
/// and in each the files of the current desktops before the plain one.
fn levels(places: &Places) -> Vec<Level> {
    let mut levels = Vec::new();
    let folders = places.config.iter().map(|folder| (folder.clone(), None));
    let data = places.data.iter().enumerate();
    let apps = data.map(|(at, folder)| (folder.join("applications"), Some(at)));
    for (folder, data) in folders.chain(apps) {
        for desktop in &places.desktops {
            let file = folder.join(format!("{}-mimeapps.list", desktop.to_lowercase()));
            levels.push(Level {
                file,
                one_desktop: true,
                data,
            });
        }
        let file = folder.join("mimeapps.list");
        levels.push(Level {
            file,
            one_desktop: false,
            data,
        });
    }
    levels
}

/// The desktop file id of the app for `kind` (`inode/directory`,
/// `x-scheme-handler/https`), or nothing when no app is set or associated.
/// `apps` is every desktop file id with the file that counts for it.
pub(crate) fn handler(
    places: &Places,
    apps: &BTreeMap<String, Found>,
    kind: &str,
) -> Option<String> {
    let files: Vec<(Level, Lists)> = levels(places)
        .into_iter()
        .map(|level| {
            let lists = read(&level.file).map(|text| Lists::parse(&text));
            (level, lists.unwrap_or_default())
        })
        .collect();
    let associated = associated(places, apps, &files, kind);
    let installed = |id: &str| {
        apps.get(id)
            .is_some_and(|found| found.entry.installed(places))
    };
    let defaults = files
        .iter()
        .filter_map(|(_, lists)| lists.default.get(kind));
    let default = defaults
        .flatten()
        .find(|id| installed(id) && associated.contains(id));
    default.or_else(|| associated.first()).cloned()
}

/// The apps associated with `kind`, most preferred first, as the
/// specification's "Adding/removing associations" computes them.
fn associated(
    places: &Places,
    apps: &BTreeMap<String, Found>,
    read: &[(Level, Lists)],
    kind: &str,
) -> Vec<String> {
    let mut results: Vec<String> = Vec::new();
    let mut blocked: HashSet<String> = HashSet::new();
    // A change applies to a file in its own folder or a less preferred one.
    let applies = |level: &Level, found: &Found| level.data.is_none_or(|at| found.level >= at);
    let usable = |id: &str, level: &Level| {
        apps.get(id)
            .is_some_and(|found| applies(level, found) && found.entry.installed(places))
    };
    for (level, lists) in read.iter().filter(|(level, _)| !level.one_desktop) {
        for id in lists.added.get(kind).into_iter().flatten() {
            if !blocked.contains(id) && usable(id, level) && !results.contains(id) {
                results.push(id.clone());
            }
        }
        blocked.extend(lists.removed.get(kind).into_iter().flatten().cloned());
        // The desktop files of an `applications` folder count after its
        // plain `mimeapps.list`, the one file of that folder read here.
        let Some(at) = level.data else {
            continue;
        };
        let here = apps.iter().filter(|(_, found)| found.level == at);
        let saying = here.filter(|(_, found)| says(&found.entry, kind));
        let ids: Vec<String> = saying.map(|(id, _)| id.clone()).collect();
        for id in &ids {
            if !blocked.contains(id) && usable(id, level) && !results.contains(id) {
                results.push(id.clone());
            }
        }
        blocked.extend(ids);
    }
    results
}

/// True when `entry` says in its `MimeType` that it opens `kind`.
fn says(entry: &Entry, kind: &str) -> bool {
    entry
        .mime_types
        .iter()
        .any(|named| named.eq_ignore_ascii_case(kind))
}

/// The whole text of `file`, or nothing when it is not there, is longer
/// than `LIST_BYTES` or is not UTF-8.
fn read(file: &Path) -> Option<String> {
    let opened = fs::File::open(file).ok()?;
    let mut bytes = Vec::new();
    // One byte more than may be there, which tells a longer file.
    let most = LIST_BYTES + 1;
    opened.take(most).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 == most {
        return None;
    }
    String::from_utf8(bytes).ok()
}
