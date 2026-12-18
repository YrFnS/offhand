//! The running apps that have a window in the listing. Nothing here asks
//! Windows about a handle again: by then it may name another window.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::App;
use windows::Win32::System::StationsAndDesktops::HDESK;

use crate::listed::Seen;
use crate::window_list;

/// One app for each process that made a window `window_list` lists, in the
/// order the listing first has a window of each, with the name its windows
/// are listed under. `desktop` is the one `window_list` lists.
pub(crate) fn list(desktop: Option<HDESK>) -> Result<Vec<App>, Error> {
    let windows = window_list::made(desktop).map_err(|error| {
        Error::new(
            ErrorCode::Io,
            format!(
                "Windows could not list the open windows: {}",
                error.message()
            ),
        )
    })?;
    let made = windows
        .iter()
        .map(|(window, maker)| (maker.seen(), maker.process, window.app.as_str()));
    Ok(count(made))
}

/// One app for each process that made a window of `windows`, which holds,
/// for each window, what the listing says of the process that made it, the
/// id the listing has for that process, and its app's name.
///
/// Two windows are of one app when the same process made both: the same id
/// and the same start, because an id alone may be a later process's. Of a
/// process Windows will not open only the id is known, so its windows are
/// one app by that id, and never the app of a process that was opened. A
/// window that closed while it was listed counts for nothing.
pub(crate) fn count<'a>(windows: impl Iterator<Item = (Seen, u32, &'a str)>) -> Vec<App> {
    // Beside each app, when its process started; its id is in the app.
    let mut apps: Vec<(Option<u64>, App)> = Vec::new();
    for (seen, unopened, name) in windows {
        let (pid, started) = match seen {
            Seen::Gone => continue,
            Seen::Unopened => (unopened, None),
            Seen::Owned(owner) => (owner.process, Some(owner.started)),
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
