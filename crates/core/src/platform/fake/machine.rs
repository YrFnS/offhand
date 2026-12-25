//! What the scripted machine has, apart from its windows: the apps and
//! displays it lists, the pictures `capture` gives, and what `open` finds
//! and opened.

use std::time::Duration;

use super::FakePlatform;
use crate::error::{Error, ErrorCode};
use crate::perception::Role;
use crate::platform::{
    App, CaptureTarget, Captured, Display, ElementAction, ElementHandle, InputEvent, OpenTarget,
    RawElement, Started, Window,
};

/// One act the fake was asked to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    Action(ElementHandle, ElementAction),
    Input(InputEvent),
}

/// What is scripted of the starts `open` makes.
#[derive(Debug, Default)]
pub(super) struct Starts {
    /// See `set_program`.
    programs: Vec<(String, String)>,
    /// See `brings`.
    brought: Vec<(String, Duration, Window, RawElement)>,
    /// See `hands_over` and `starts_empty`.
    ended: bool,
    empty: bool,
    /// See `note`.
    pub(super) notes: Vec<String>,
    /// See `clipboard_of`.
    pub(super) clipboard: Option<super::clipboard::FakeClipboard>,
}

fn name_of(target: &OpenTarget) -> &str {
    match target {
        OpenTarget::Address(name) | OpenTarget::Folder(name) | OpenTarget::App(name) => name,
    }
}

impl FakePlatform {
    /// Makes every field go on holding what it held when a text is set, as
    /// an editor drawn by a web page does. Without this, a field that says
    /// what it holds then says that text.
    pub const fn keep_text(&mut self) {
        self.keeps_text = true;
    }

    /// Notes `action`, and puts the text it sets into the script.
    pub(super) fn receives(&mut self, element: ElementHandle, action: &ElementAction) {
        self.received
            .push(Received::Action(element, action.clone()));
        let ElementAction::SetValue(text) = action else {
            return;
        };
        let trees = self.scripted.iter_mut().map(|(_, tree)| tree);
        let mut nodes: Vec<_> = trees.filter(|_| !self.keeps_text).collect();
        while let Some(node) = nodes.pop() {
            if node.handle == element && node.role == Role::TextField && node.value.is_some() {
                node.value = Some(text.clone());
            }
            nodes.extend(&mut node.children);
        }
    }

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

    /// Scripts that `windows` lists what `open` starts for `name`, an app
    /// or an address, as `app`, which `started` answers once it has. With
    /// nothing scripted for it `started` cannot say.
    pub fn set_program(&mut self, name: &str, app: &str) {
        self.starts.programs.push((name.to_owned(), app.to_owned()));
    }

    /// Scripts that each start hands over to the copy that runs, and ends.
    pub fn hands_over(&mut self) {
        self.starts.ended = true;
    }

    /// Scripts the window that opening `name` brings, `after` a time that
    /// the session then sleeps through `sleeper`.
    pub fn brings(&mut self, name: &str, after: Duration, window: Window, tree: RawElement) {
        let brought = (name.to_owned(), after, window, tree);
        self.starts.brought.push(brought);
    }

    /// Scripts what `notes` answers the next time it is asked, after what
    /// was scripted for it before.
    pub fn note(&mut self, said: &str) {
        self.starts.notes.push(said.to_owned());
    }

    /// The thing on this machine that `open` finds for `target`.
    pub(super) fn found(&self, target: &OpenTarget, names: usize) -> Result<OpenTarget, Error> {
        match target {
            // Every scheme has an app on this machine.
            OpenTarget::Address(_) => Ok(target.clone()),
            OpenTarget::Folder(path) if self.folders.contains(path) => Ok(target.clone()),
            OpenTarget::Folder(path) => Err(Error::new(
                ErrorCode::InvalidCommand,
                format!("no folder is at `{path}`"),
            )),
            OpenTarget::App(name) => {
                let at = crate::platform::pick(&self.installed, name, names)?;
                Ok(OpenTarget::App(self.installed[at].clone()))
            }
        }
    }

    /// Notes that `open` opened `target`, and brings its windows.
    pub(super) fn start(&mut self, target: OpenTarget) {
        let name = name_of(&target).to_owned();
        self.opened.push(target);
        for (of, after, window, tree) in self.starts.brought.clone() {
            if of == name {
                self.set_window_after(self.slept() + after, window, tree);
            }
        }
    }

    /// What `Platform::started` answers.
    pub(super) fn started_by(&self, name: Option<&str>) -> Option<Started> {
        let asked = |target: &&OpenTarget| {
            name.is_none_or(|name| name_of(target).eq_ignore_ascii_case(name))
        };
        let opened = name_of(self.opened.iter().rev().find(asked)?);
        let mut programs = self.starts.programs.iter();
        let (_, app) = programs.find(|(of, _)| of == opened)?;
        Some(Started {
            app: app.clone(),
            alone: self.opened.len() == 1 && self.starts.empty,
            ended: self.starts.ended,
        })
    }

    /// Scripts that this desktop was empty before the first `open`.
    pub fn starts_empty(&mut self) {
        self.starts.empty = true;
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
