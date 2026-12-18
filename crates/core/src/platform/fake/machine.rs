//! What the scripted machine has, apart from its windows: the apps and
//! displays it lists, and what `open` finds and opened.

use super::FakePlatform;
use crate::platform::{App, Display, OpenTarget};

impl FakePlatform {
    /// Scripts the apps `apps` lists, in place of any scripted before. The
    /// fake does not count them from its windows: a test scripts both.
    pub fn set_apps(&mut self, apps: Vec<App>) {
        self.apps = apps;
    }

    /// Scripts the displays `displays` lists, in place of any scripted
    /// before. A fake with none scripted is a desktop with no display.
    pub fn set_displays(&mut self, displays: Vec<Display>) {
        self.displays = displays;
    }

    /// Scripts the apps installed on this machine, running or not, by the
    /// names `open` finds them under, in place of those scripted before. A
    /// new fake has none.
    pub fn set_installed(&mut self, names: &[&str]) {
        self.installed = names.iter().map(|&name| name.to_owned()).collect();
    }

    /// Scripts the folders this machine has, by their paths, in place of
    /// those scripted before. A new fake has none, and no file.
    pub fn set_folders(&mut self, paths: &[&str]) {
        self.folders = paths.iter().map(|&path| path.to_owned()).collect();
    }

    /// Everything `open` opened, oldest first. An app is listed under the
    /// name the machine has for it, not the one it was asked for by.
    pub fn opened(&self) -> &[OpenTarget] {
        &self.opened
    }
}
