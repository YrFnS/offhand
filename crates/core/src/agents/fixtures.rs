//! A folder of its own for each test, and the agents in it. No test of the
//! list ever opens the one of the person at this machine.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use super::{Files, Seat};
use crate::desktop::Desktop;
use crate::modes::Mode;
use crate::platform::{Window, WindowHandle};

/// A new folder, removed at the end of the test.
pub(crate) struct Folder(PathBuf);

impl Folder {
    /// `name` is the test's own: tests run at once.
    pub fn new(name: &str) -> Self {
        let name = format!("offhand-agents-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).expect("a folder in the folder for temporary files");
        Self(folder)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn files(&self) -> Files {
        Files::new(self.0.clone(), OpenOptions::new())
    }

    /// One more agent, in background mode on its own desktop, in the list
    /// or not.
    pub fn maybe(&self, client: &str) -> Seat {
        let files = self.files();
        Seat::new(client, Mode::Background, Desktop::Own, move || {
            Ok(files.clone())
        })
    }

    /// `maybe`, in the list.
    pub fn agent(&self, client: &str) -> Seat {
        let seat = self.maybe(client);
        seat.listed().expect("it joins the list");
        seat
    }

    /// The names of the files, in order.
    pub fn names(&self) -> Vec<String> {
        let files = std::fs::read_dir(&self.0).expect("the folder is there");
        let mut names: Vec<String> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A window of `app` titled `title`.
pub(crate) fn window(handle: u64, app: &str, title: &str) -> Window {
    Window {
        handle: WindowHandle(handle),
        app: app.to_owned(),
        title: title.to_owned(),
        bounds: crate::perception::Bounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        focused: false,
    }
}
