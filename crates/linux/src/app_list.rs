//! The running apps that have a window in the listing.

use offhand_core::platform::{App, Window};

use crate::window_list::Maker;

/// The apps behind the windows that `made` lists.
pub(crate) fn of(made: &[(Window, Maker)]) -> Vec<App> {
    let made = made.iter();
    count(made.map(|(window, maker)| (maker.pid, maker.started, window.app.as_str())))
}

/// One app for each process behind a window of `windows`, which holds, for
/// each window, the process id it carries, when that process started, and
/// its app's name, in the order the listing first has a window of each.
///
/// Two windows are of one app when the same process is behind both: the
/// same id and the same start, because an id alone may be a later
/// process's. A window counts for no app when it carries no process id, or
/// one of a process `/proc` does not show: the id is what the window's own
/// app wrote, so it may name a process that ended or never was, and only a
/// process that is there is a running app.
pub(crate) fn count<'a>(
    windows: impl Iterator<Item = (Option<u32>, Option<u64>, &'a str)>,
) -> Vec<App> {
    // Beside each app, when its process started; its id is in the app.
    let mut apps: Vec<(u64, App)> = Vec::new();
    for (pid, started, name) in windows {
        let (Some(pid), Some(started)) = (pid, started) else {
            continue;
        };
        let mut listed = apps.iter_mut();
        match listed.find(|(began, app)| *began == started && app.pid == pid) {
            Some((_, app)) => app.windows += 1,
            None => {
                let name = name.to_owned();
                let windows = 1;
                apps.push((started, App { name, pid, windows }));
            }
        }
    }
    apps.into_iter().map(|(_, app)| app).collect()
}
