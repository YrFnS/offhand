//! The names `open` was given on the agent's own desktop, each with the
//! name `window_list` lists its app under, and what was started there last.
//! A Start menu entry is seldom called what its program file is ("Character
//! Map" starts `charmap.exe`), and a caller asks for the window of the app
//! by the name it opened.

use std::cell::{Cell, RefCell};

use offhand_core::platform::Started;
use windows::Win32::Foundation::ERROR_INVALID_PARAMETER;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::Owned;

use crate::mapping::app_name;
use crate::own_open::ended;

#[derive(Default)]
pub(crate) struct Opened {
    names: RefCell<Vec<(String, String)>>,
    /// The app of the process started last, and the id of that process.
    latest: RefCell<Option<(String, u32)>>,
    /// How many processes were started.
    starts: Cell<usize>,
}

/// `name` as `open` compares it: no case and no spaces around it.
fn compared(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Whether the process that got `id` has ended. No handle to it is kept to
/// ask by, since Windows may list an ended process for as long as one is
/// open, and `open` waits for those that end (see `own_open`).
// shortcut: another process may have the id by now and would be taken for
// it, so the app counts as running; compare start times if that ever hides
// a window that was brought back.
fn over(id: u32) -> bool {
    // SAFETY: the call takes no pointer; an id that names no process fails.
    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) } {
        // SAFETY: the handle came from `OpenProcess` just above, and nothing
        // else closes it.
        Ok(process) => ended(*unsafe { Owned::new(process) }),
        Err(error) => error.code() == ERROR_INVALID_PARAMETER.to_hresult(),
    }
}

impl Opened {
    /// Notes that the program at `path` was started as the process `id`.
    pub(crate) fn begun(&self, path: &str, id: u32) {
        self.starts.set(self.starts.get() + 1);
        *self.latest.borrow_mut() = Some((app_name(path), id));
    }

    /// Notes that `open` was asked for `name` and started the program at
    /// `path`. The latest start by a name is the one it stands for.
    pub(crate) fn note(&self, name: &str, path: &str) {
        let name = compared(name);
        let mut opened = self.names.borrow_mut();
        opened.retain(|(earlier, _)| *earlier != name);
        opened.push((name, app_name(path)));
    }

    /// What `Platform::started` answers.
    pub(crate) fn started(&self, name: Option<&str>) -> Option<Started> {
        let latest = self.latest.borrow();
        let (last, id) = latest.as_ref()?;
        let app = name.map_or_else(|| Some(last.clone()), |name| self.app(name))?;
        Some(Started {
            alone: self.starts.get() == 1,
            ended: app == *last && over(*id),
            app,
        })
    }

    /// The app that was started by `name`, when one was. Two names that
    /// started the same app find none: a window of it may be the other's,
    /// and a caller that asks by a name has to get that one's.
    pub(crate) fn app(&self, name: &str) -> Option<String> {
        let name = compared(name);
        let opened = self.names.borrow();
        let (_, app) = opened.iter().find(|(given, _)| *given == name)?;
        let mut others = opened.iter().filter(|(given, _)| *given != name);
        let shared = others.any(|(_, other)| compared(other) == compared(app));
        (!shared).then(|| app.clone())
    }
}
