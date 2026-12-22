//! The names `open` was given on the agent's own desktop, each with the
//! name `window_list` lists its app under. A Start menu entry is seldom
//! called what its program file is ("Character Map" starts `charmap.exe`),
//! and a caller asks for the window of the app by the name it opened.

use std::cell::RefCell;

use crate::mapping::app_name;

#[derive(Default)]
pub(crate) struct Opened(RefCell<Vec<(String, String)>>);

/// `name` as `open` compares it: no case and no spaces around it.
fn compared(name: &str) -> String {
    name.trim().to_lowercase()
}

impl Opened {
    /// Notes that `open` was asked for `name` and started the program at
    /// `path`. The latest start by a name is the one it stands for.
    pub(crate) fn note(&self, name: &str, path: &str) {
        let name = compared(name);
        let mut opened = self.0.borrow_mut();
        opened.retain(|(earlier, _)| *earlier != name);
        opened.push((name, app_name(path)));
    }

    /// The app that was started by `name`, when one was. Two names that
    /// started the same app find none: a window of it may be the other's,
    /// and the first window a session reads is its window for good.
    pub(crate) fn app(&self, name: &str) -> Option<String> {
        let name = compared(name);
        let opened = self.0.borrow();
        let (_, app) = opened.iter().find(|(given, _)| *given == name)?;
        let mut others = opened.iter().filter(|(given, _)| *given != name);
        let shared = others.any(|(_, other)| compared(other) == compared(app));
        (!shared).then(|| app.clone())
    }
}
