//! Where the desktop keeps its apps and its choice of app for a kind of
//! file: the folders of the XDG Base Directory specification, read from the
//! environment once, so that the rest is tested with folders of a test's own.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::PathBuf;

use offhand_core::config::Apps;

/// The folders and names `open` reads, each as the environment gave it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Places {
    /// `$XDG_DATA_HOME`, then each of `$XDG_DATA_DIRS`: the folders that
    /// hold an `applications` folder, the first the most preferred.
    pub(crate) data: Vec<PathBuf>,
    /// `$XDG_CONFIG_HOME`, then each of `$XDG_CONFIG_DIRS`, the first the
    /// most preferred.
    pub(crate) config: Vec<PathBuf>,
    /// The names in `$XDG_CURRENT_DESKTOP`, as written there.
    pub(crate) desktops: Vec<String>,
    /// The folders of `$PATH`, where a program named without a path is.
    pub(crate) path: Vec<PathBuf>,
    /// The apps that `open` does not start (`open::Kept`). The environment
    /// names none: they are the `[apps]` settings.
    pub(crate) apps: Apps,
}

impl Places {
    /// The places this process's environment names.
    pub(crate) fn from_env() -> Self {
        Self::from_vars(|name| std::env::var_os(name))
    }

    /// The places that `var` names, which gives the value of an environment
    /// variable by its name. As the specification says: a variable that is
    /// not set or is empty takes its default, and a path in one that is not
    /// absolute is left out. A folder named twice counts where it is first.
    pub(crate) fn from_vars(var: impl Fn(&str) -> Option<OsString>) -> Self {
        let set = |name: &str| var(name).filter(|value| !value.is_empty());
        let home = set("HOME")
            .map(PathBuf::from)
            .filter(|home| home.is_absolute());
        let under_home = |rest: &str| home.as_ref().map(|home| home.join(rest));
        let one = |name: &str, default: Option<PathBuf>| {
            set(name).map_or(default, |value| Some(PathBuf::from(value)))
        };
        let many = |name: &str, default: &str| {
            let value = set(name).unwrap_or_else(|| OsString::from(default));
            std::env::split_paths(&value).collect::<Vec<_>>()
        };
        let mut data = Vec::from_iter(one("XDG_DATA_HOME", under_home(".local/share")));
        data.extend(many("XDG_DATA_DIRS", "/usr/local/share/:/usr/share/"));
        let mut config = Vec::from_iter(one("XDG_CONFIG_HOME", under_home(".config")));
        config.extend(many("XDG_CONFIG_DIRS", "/etc/xdg"));
        let desktops = set("XDG_CURRENT_DESKTOP").map_or_else(Vec::new, |value| {
            let value = value.to_string_lossy().into_owned();
            let names = value.split(':').filter(|name| !name.is_empty());
            names.map(str::to_owned).collect()
        });
        let path =
            set("PATH").map_or_else(Vec::new, |value| std::env::split_paths(&value).collect());
        Self {
            data: absolute_once(data),
            config: absolute_once(config),
            desktops,
            path: absolute_once(path),
            apps: Apps::default(),
        }
    }
}

/// `paths` without the ones that are not absolute, and each only where it
/// is first.
fn absolute_once(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let kept = paths.into_iter().filter(|path| path.is_absolute());
    kept.filter(|path| seen.insert(path.clone())).collect()
}
