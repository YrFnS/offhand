//! A Windows Forms window with drop-down lists on a desktop of offhand's
//! own (`lists.ps1`), for the tests of what becomes of them. Windows
//! PowerShell makes it, in a job that ends with the test. Nothing comes to
//! the person's desktop.

use std::path::{Path, PathBuf};
use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;

use crate::own_browser_edge::{Job, start};
use crate::own_desk::{all, find, wait_for};

/// How long the platform waits for the app, as by default.
pub const WAIT: Duration = Duration::from_secs(3);
/// What the label starts with that notes what the app hears of its lists.
const HEARD: &str = "heard:";

pub struct Form {
    pub platform: WindowsPlatform,
    pub window: WindowHandle,
    pub job: Job,
}

/// Starts the window called `title` on `desktop`, as `what` says.
pub fn show(job: &Job, desktop: &str, styles: bool, what: &str, title: &str) {
    let styles = if styles { "on" } else { "off" };
    let arguments = format!("{styles} {what} {title}");
    run(job, desktop, &shell(), "lists.ps1", &arguments);
}

/// Windows PowerShell, whose Windows Forms are those of .NET Framework.
pub fn shell() -> PathBuf {
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe")
}

/// Runs the script `name` of this folder in `shell` on `desktop`.
fn run(job: &Job, desktop: &str, shell: &Path, name: &str, arguments: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/own_forms");
    let script = folder.join(name);
    let script = script.display();
    let arguments =
        format!("-NoProfile -Sta -ExecutionPolicy Bypass -File \"{script}\" {arguments}");
    start(job, desktop, shell, &arguments).expect("the stand-in starts");
}

/// The window called `title`, once it is there, within a minute: on GitHub's
/// runner PowerShell 7 twice showed none within 30 s.
pub fn listed(platform: &mut WindowsPlatform, title: &str) -> WindowHandle {
    let mut shown = || {
        let windows = platform.windows().expect("the desktop's windows");
        let found = windows.into_iter().find(|window| window.title == title);
        found.map(|window| window.handle)
    };
    let window = (0..6).find_map(|_| wait_for(&mut shown));
    window.expect("the stand-in shows its window")
}

impl Form {
    pub fn start(styles: bool, what: &str) -> Self {
        Self::shown(|job, desktop| show(job, desktop, styles, what, "stand-in"))
    }

    /// The window that the script `name` of this folder shows in `shell`.
    pub fn of(shell: &Path, name: &str, arguments: &str) -> Self {
        Self::shown(|job, desktop| run(job, desktop, shell, name, arguments))
    }

    fn shown(show: impl FnOnce(&Job, &str)) -> Self {
        let mut platform = WindowsPlatform::on_own_desktop(WAIT)
            .expect("Windows makes a desktop and UI Automation starts");
        let desktop = platform.own_desktop().expect("it has one").to_owned();
        let job = Job::new();
        show(&job, &desktop);
        Self {
            window: listed(&mut platform, "stand-in"),
            platform,
            job,
        }
    }

    pub fn read(&mut self) -> RawElement {
        let read = self.platform.snapshot(self.window);
        read.expect("the window is read")
    }

    pub fn act_on(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.platform.act(element, action)
    }

    pub fn act(
        &mut self,
        (role, name): (Role, &str),
        action: &ElementAction,
    ) -> Result<(), String> {
        let element = find(&self.read(), role, name).handle;
        self.act_on(element, action).map_err(|error| error.message)
    }

    pub fn set(&mut self, on: (Role, &str), text: &str) -> Result<(), String> {
        self.act(on, &ElementAction::SetValue(text.to_owned()))
    }

    /// Presses the button that opens the list `name`, or closes it.
    pub fn press_button_of(&mut self, name: &str) {
        let list = find(&self.read(), Role::ComboBox, name);
        let mut parts = list.children.iter();
        let button = parts.find(|part| part.role == Role::Button);
        let button = button.expect("a list has its button").handle;
        let done = self.act_on(button, &ElementAction::Press);
        done.expect("the button is pressed");
    }

    /// What the app has heard of its lists.
    pub fn heard(&mut self) -> String {
        let root = self.read();
        let label = all(&root).into_iter().find(|e| e.name.starts_with(HEARD));
        label.expect("the window has its label").name[HEARD.len()..].to_owned()
    }

    /// What the app heard of its lists while `done` ran.
    pub fn news(&mut self, done: impl FnOnce(&mut Self)) -> String {
        let before = self.heard().len();
        done(self);
        self.heard()[before..].to_owned()
    }

    /// The option the list `name` shows.
    pub fn shows(&mut self, name: &str) -> String {
        let list = find(&self.read(), Role::ComboBox, name);
        list.value.expect("a list has a value")
    }
}

/// The options `root` lists, by name.
pub fn options(root: &RawElement) -> Vec<String> {
    let options = all(root).into_iter().filter(|e| e.role == Role::ListItem);
    options.map(|option| option.name.clone()).collect()
}

/// What `root` lists beside open lists and the names of buttons, which say
/// what is open, and the label.
pub fn rest(root: &RawElement) -> Vec<(Role, String, Option<String>)> {
    let shown = all(root).into_iter().filter(|element| {
        !matches!(element.role, Role::List | Role::ListItem | Role::Button)
            && !element.name.starts_with(HEARD)
    });
    shown
        .map(|e| (e.role, e.name.clone(), e.value.clone()))
        .collect()
}
