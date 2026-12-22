//! What the scripted machine has, apart from its windows: the apps and
//! displays it lists, the pictures `capture` gives, and what `open` finds
//! and opened.

use super::FakePlatform;
use crate::platform::{App, CaptureTarget, Captured, Display, OpenTarget};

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

    /// Scripts the picture `capture` gives of `target`, in place of any
    /// scripted for it before. A window or a display with no picture
    /// scripted has none to give.
    pub fn set_picture(&mut self, target: CaptureTarget, picture: Captured) {
        self.pictures.retain(|(of, _)| *of != target);
        self.pictures.push((target, picture));
    }

    /// The target of every call to `capture`, oldest first, also of a call
    /// that failed or had no picture to give.
    pub fn captured(&self) -> &[CaptureTarget] {
        &self.captured
    }

    /// Scripts the apps installed on this machine, running or not, by the
    /// names `open` finds them under, in place of those scripted before. A
    /// new fake has none.
    pub fn set_installed(&mut self, names: &[&str]) {
        self.installed = names.iter().map(|&name| name.to_owned()).collect();
    }

    /// Scripts that `windows` lists the installed app called `name` as
    /// `app`, which `opened_as` answers once `open` has opened it.
    pub fn set_program(&mut self, name: &str, app: &str) {
        self.programs.push((name.to_owned(), app.to_owned()));
    }

    /// What `Platform::opened_as` answers.
    pub(super) fn program_of(&self, name: &str) -> Option<String> {
        let opened = |of: &str| self.opened.contains(&OpenTarget::App(of.to_owned()));
        let mut programs = self.programs.iter();
        let found = programs.find(|(of, _)| of.eq_ignore_ascii_case(name) && opened(of));
        found.map(|(_, app)| app.clone())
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
