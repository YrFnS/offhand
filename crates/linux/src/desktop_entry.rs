//! One `.desktop` file, as the Desktop Entry specification writes it: the
//! keys of its `[Desktop Entry]` group that `open` needs, read as data.
//! Nothing in the file is run here; `exec` reads its command line.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::xdg::Places;

/// The keys of a `[Desktop Entry]` group that `open` reads. A key that is
/// not there reads as empty, or as false.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    /// `Type`.
    pub(crate) kind: String,
    /// `Name`, without a locale: `Name[de]` and the like are not read.
    pub(crate) name: String,
    /// `Exec`, with the string escapes undone and the quoting kept.
    pub(crate) exec: Option<String>,
    /// `TryExec`.
    pub(crate) try_exec: Option<String>,
    /// `Path`: the folder the program runs in.
    pub(crate) path: Option<String>,
    /// `Icon`, for `%i`.
    pub(crate) icon: Option<String>,
    pub(crate) no_display: bool,
    pub(crate) hidden: bool,
    pub(crate) terminal: bool,
    pub(crate) dbus_activatable: bool,
    pub(crate) only_show_in: Option<Vec<String>>,
    pub(crate) not_show_in: Option<Vec<String>>,
    /// `MimeType`: the kinds of file and the schemes the app says it opens.
    pub(crate) mime_types: Vec<String>,
}

impl Entry {
    /// The entry that `text` holds. Only the group `[Desktop Entry]` is
    /// read, the first time it comes; of a key written twice there, the
    /// first counts. Comments, blank lines, other groups and keys with a
    /// locale are passed over, and so is a line that is none of these.
    pub(crate) fn parse(text: &str) -> Self {
        let mut entry = Self::default();
        // A set, so that a file of many keys is read in one pass over them.
        let mut seen: HashSet<&str> = HashSet::new();
        let mut inside = false;
        let mut done = false;
        for line in text.lines() {
            let line = line.trim_start();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(group) = line.strip_prefix('[') {
                let header = group.trim_end().strip_suffix(']');
                done |= inside;
                inside = !done && header == Some("Desktop Entry");
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim_end();
            if !inside || !seen.insert(key) {
                continue;
            }
            entry.take(key, value.trim_start());
        }
        entry
    }

    fn take(&mut self, key: &str, value: &str) {
        let text = || Some(unescape(value));
        let truth = value.trim_end() == "true";
        match key {
            "Type" => self.kind = unescape(value),
            "Name" => self.name = unescape(value),
            "Exec" => self.exec = text(),
            "TryExec" => self.try_exec = text(),
            "Path" => self.path = text(),
            "Icon" => self.icon = text(),
            "NoDisplay" => self.no_display = truth,
            "Hidden" => self.hidden = truth,
            "Terminal" => self.terminal = truth,
            "DBusActivatable" => self.dbus_activatable = truth,
            "OnlyShowIn" => self.only_show_in = Some(list(value)),
            "NotShowIn" => self.not_show_in = Some(list(value)),
            "MimeType" => self.mime_types = list(value),
            _ => {}
        }
    }

    /// True for an app that can be started: of the type `Application`, not
    /// `Hidden` (which counts as deleted), and with its `TryExec` program
    /// there, when it names one.
    pub(crate) fn installed(&self, places: &Places) -> bool {
        let tried = self
            .try_exec
            .as_deref()
            .filter(|program| !program.is_empty());
        self.kind == "Application"
            && !self.hidden
            && tried.is_none_or(|named| program(named, places).is_some())
    }

    /// True for an app the desktop lists: installed, not `NoDisplay`, and
    /// shown in the current desktop. With `OnlyShowIn`, one of the current
    /// desktops must be in it, so where no desktop is named it is shown in
    /// none; with `NotShowIn`, none of them may be.
    pub(crate) fn listed(&self, places: &Places) -> bool {
        let current = |names: &Vec<String>| places.desktops.iter().any(|name| names.contains(name));
        self.installed(places)
            && !self.no_display
            && !self.name.is_empty()
            && self.only_show_in.as_ref().is_none_or(current)
            && !self.not_show_in.as_ref().is_some_and(current)
    }
}

/// The value of a string key with its escapes undone: `\s`, `\n`, `\t`,
/// `\r` and `\\`. A `\` before any other character stays as it is.
pub(crate) fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The items of a list value: split at each `;` that no `\` escapes, each
/// item with its escapes undone, and the empty ones left out.
pub(crate) fn list(value: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut item = String::new();
    let mut chars = value.trim_end().chars();
    while let Some(c) = chars.next() {
        match c {
            ';' => items.push(std::mem::take(&mut item)),
            '\\' => match chars.next() {
                Some(';') => item.push(';'),
                Some(other) => {
                    item.push('\\');
                    item.push(other);
                }
                None => item.push('\\'),
            },
            _ => item.push(c),
        }
    }
    items.push(item);
    let items = items.iter().map(|item| unescape(item));
    items.filter(|item| !item.is_empty()).collect()
}

/// The executable file that `program` names, for `TryExec` and for `Exec`
/// alike: itself when it is a whole path, and otherwise the first of that
/// name in the folders of `$PATH`, of which `places` keeps only those named
/// by a whole path.
pub(crate) fn program(program: &str, places: &Places) -> Option<PathBuf> {
    let runs = |path: &Path| {
        fs::metadata(path)
            .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
    };
    let path = Path::new(program);
    if path.is_absolute() {
        runs(path).then(|| path.to_owned())
    } else if program.contains('/') {
        // A path from wherever offhand happens to run names nothing.
        None
    } else {
        let mut named = places.path.iter().map(|folder| folder.join(program));
        named.find(|path| runs(path))
    }
}
