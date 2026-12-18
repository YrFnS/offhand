//! A scripted platform, so core is tested with no desktop.

use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::action::ElementAction;
use super::answer::Answer;
use super::capture::{CaptureTarget, Captured};
pub use super::fake_person::FakePerson;
use super::input::{InputEvent, InputKey};
use super::interface::Platform;
use super::listing::{App, Display};
use super::open::{OpenTarget, pick};
use super::person::{PersonInput, PersonWatch};
use super::tree::{ElementHandle, RawElement};
use super::window::{Window, WindowHandle};
use crate::actions::Key;
use crate::error::{Error, ErrorCode};
use crate::perception::Bounds;

mod sleep;

/// One act the fake was asked to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    Action(ElementHandle, ElementAction),
    Input(InputEvent),
}

/// A platform that answers from a script and records what it is told to
/// do. It checks nothing: any handle is accepted by `act`, and no act
/// changes the script.
///
/// The scripted trees are the screen. `focused` and `element` answer from
/// them as they are when asked, so scripting a window again is a screen
/// that changed, and the element a tree marks as focused holds the focus.
/// A screen scripted with `set_window_after` changes while a session
/// sleeps through `sleeper`.
///
/// Nobody sits at this machine unless a test scripts them: a question
/// with no answer scripted gets none, which is `Answer::TimedOut`, and a
/// watched key is pressed only when a test scripts the press. The same
/// holds for the mouse and the keyboard as a whole: see `person`.
#[derive(Debug, Default)]
pub struct FakePlatform {
    scripted: Vec<(Window, RawElement)>,
    received: Vec<Received>,
    answers: VecDeque<Answer>,
    asked: Vec<(String, Duration)>,
    pressed: VecDeque<Vec<Instant>>,
    watched: Vec<Key>,
    /// How long after a post of the watched key its press is stamped, when
    /// the desktop counts offhand's own presses.
    echo: Option<Duration>,
    echoed: Vec<Instant>,
    person: FakePerson,
    pictures: Vec<(CaptureTarget, Captured)>,
    captured: Vec<CaptureTarget>,
    apps: Vec<App>,
    displays: Vec<Display>,
    /// The names `open` finds apps under, running or not.
    installed: Vec<String>,
    folders: Vec<String>,
    opened: Vec<OpenTarget>,
    /// How many calls go through before the one that fails, and its error.
    failure: Option<(usize, Error)>,
    /// How long the session under test has slept in all, as `sleeper`
    /// counts it.
    slept: Rc<Cell<Duration>>,
    /// The screens still to come, each with the time slept that brings it.
    later: Vec<(Duration, Window, RawElement)>,
    /// The rectangles other windows cover, on a desktop that can say which
    /// window shows at a point. None on one that cannot.
    covers: Option<Vec<Bounds>>,
}

impl FakePlatform {
    pub fn new() -> Self {
        Self::default()
    }

    /// Scripts a window and its tree, in place of any window with the same
    /// handle.
    pub fn set_window(&mut self, window: Window, tree: RawElement) {
        self.scripted.retain(|(old, _)| old.handle != window.handle);
        self.scripted.push((window, tree));
    }

    /// Makes the next call to any `Platform` method fail with `error` and
    /// do nothing else.
    pub fn fail_next(&mut self, error: Error) {
        self.fail_after(0, error);
    }

    /// Lets the next `calls` calls to `Platform` methods through, then
    /// makes the one after them fail with `error` and do nothing else.
    pub fn fail_after(&mut self, calls: usize, error: Error) {
        self.failure = Some((calls, error));
    }

    /// Every action and input event that succeeded, oldest first. Reads
    /// and questions are not listed.
    pub fn received(&self) -> &[Received] {
        &self.received
    }

    /// Scripts what the person says to one question. Answers are given in
    /// the order they were scripted, one for each question.
    pub fn answer(&mut self, answer: Answer) {
        self.answers.push_back(answer);
    }

    /// Every question `confirm` showed, oldest first, with how long it was
    /// told to wait.
    pub fn asked(&self) -> &[(String, Duration)] {
        &self.asked
    }

    /// Scripts what the person does with the watched key: the moments one
    /// call to `presses` reports, oldest first. Each call that reads a
    /// watch already started takes the oldest script; with none left, the
    /// person pressed nothing.
    pub fn press(&mut self, moments: &[Instant]) {
        self.pressed.push_back(moments.to_vec());
    }

    /// Makes this desktop count the keys offhand posts, as a real one does:
    /// its watch cannot tell them from the person's. From now on, each time
    /// `input` posts the watched key going down, the next `presses` reports
    /// a press stamped `lag` after that post, beside what is scripted.
    pub fn echo(&mut self, lag: Duration) {
        self.echo = Some(lag);
    }

    /// The person's own mouse and keyboard, for a test to script, and what
    /// the watch for them was asked. That watch is not one of the calls
    /// `fail_next` and `fail_after` count: it fails by its own script.
    pub const fn person(&mut self) -> &mut FakePerson {
        &mut self.person
    }

    /// Every key a watch was started for, oldest first.
    pub fn watched(&self) -> &[Key] {
        &self.watched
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

    /// Makes this a desktop that can say which window shows at a point, as
    /// a new fake cannot: a scripted window shows at each point of its
    /// rectangle that none of `covers` holds. Each of them is a window that
    /// is not listed and stays on top.
    pub fn set_covers(&mut self, covers: &[Bounds]) {
        self.covers = Some(covers.to_vec());
    }

    /// Everything `open` opened, oldest first. An app is listed under the
    /// name the machine has for it, not the one it was asked for by.
    pub fn opened(&self) -> &[OpenTarget] {
        &self.opened
    }

    /// Where every `Platform` method starts: the screens whose time has
    /// come are put up, and the call fails when a test scripted that.
    fn injected_failure(&mut self) -> Result<(), Error> {
        let slept = self.slept.get();
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.later)
            .into_iter()
            .partition(|(after, ..)| *after <= slept);
        self.later = later;
        for (_, window, tree) in due {
            self.set_window(window, tree);
        }
        match self.failure.take() {
            Some((0, error)) => Err(error),
            Some((calls, error)) => {
                self.failure = Some((calls - 1, error));
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn tree(&self, window: WindowHandle) -> Result<&RawElement, Error> {
        self.scripted
            .iter()
            .find(|(scripted, _)| scripted.handle == window)
            .map(|(_, tree)| tree)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::StaleRef,
                    format!("no window has the handle {}", window.0),
                )
            })
    }
}

/// The first element at or below `node`, in tree order, that `wanted` says
/// yes to.
fn find<'a>(node: &'a RawElement, wanted: &dyn Fn(&RawElement) -> bool) -> Option<&'a RawElement> {
    if wanted(node) {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, wanted))
}

fn without_children(node: &RawElement) -> RawElement {
    RawElement {
        children: Vec::new(),
        ..node.clone()
    }
}

impl Platform for FakePlatform {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.injected_failure()?;
        Ok(self.scripted.iter().map(|(w, _)| w.clone()).collect())
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.injected_failure()?;
        self.tree(window).cloned()
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.injected_failure()?;
        let holds_focus = |node: &RawElement| node.state.focused;
        Ok(find(self.tree(window)?, &holds_focus).map(without_children))
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.injected_failure()?;
        let is_it = |node: &RawElement| node.handle == element;
        self.scripted
            .iter()
            .find_map(|(_, tree)| find(tree, &is_it))
            .map(without_children)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::StaleRef,
                    format!("no element has the handle {}", element.0),
                )
            })
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.injected_failure()?;
        self.received
            .push(Received::Action(element, action.clone()));
        Ok(())
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.injected_failure()?;
        if let (Some(lag), Some(key)) = (self.echo, self.watched.last())
            && *event == InputEvent::KeyDown(InputKey::Key(*key))
        {
            self.echoed.push(Instant::now() + lag);
        }
        self.received.push(Received::Input(event.clone()));
        Ok(())
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.injected_failure()?;
        self.asked.push((question.to_owned(), wait));
        self.person.answered();
        Ok(self.answers.pop_front().unwrap_or(Answer::TimedOut))
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.injected_failure()?;
        // As on a real desktop, the call that starts a watch has seen no
        // press yet.
        if self.watched.last() != Some(&key) {
            self.watched.push(key);
            return Ok(Vec::new());
        }
        let mut pressed = self.pressed.pop_front().unwrap_or_default();
        pressed.append(&mut self.echoed);
        pressed.sort();
        Ok(pressed)
    }

    fn capture(&mut self, target: CaptureTarget) -> Result<Captured, Error> {
        self.captured.push(target);
        self.injected_failure()?;
        let scripted = self.pictures.iter().find(|(of, _)| *of == target);
        if let Some((_, picture)) = scripted {
            return Ok(picture.clone());
        }
        Err(match target {
            CaptureTarget::Window(window) => match self.tree(window) {
                // As a minimised window on a real desktop.
                Ok(_) => Error::new(
                    ErrorCode::Unsupported,
                    format!("the window {} shows no picture", window.0),
                ),
                Err(gone) => gone,
            },
            CaptureTarget::Display(number) => Error::new(
                ErrorCode::StaleRef,
                format!("no display has the number {number}"),
            ),
        })
    }

    fn apps(&mut self) -> Result<Vec<App>, Error> {
        self.injected_failure()?;
        Ok(self.apps.clone())
    }

    fn displays(&mut self) -> Result<Vec<Display>, Error> {
        self.injected_failure()?;
        Ok(self.displays.clone())
    }

    fn open(&mut self, target: &OpenTarget, names: usize) -> Result<(), Error> {
        self.injected_failure()?;
        let opened = match target {
            // Every scheme has an app on this machine.
            OpenTarget::Address(_) => target.clone(),
            OpenTarget::Folder(path) if self.folders.contains(path) => target.clone(),
            OpenTarget::Folder(path) => {
                return Err(Error::new(
                    ErrorCode::InvalidCommand,
                    format!("no folder is at `{path}`"),
                ));
            }
            OpenTarget::App(name) => {
                OpenTarget::App(self.installed[pick(&self.installed, name, names)?].clone())
            }
        };
        self.opened.push(opened);
        Ok(())
    }

    fn person_input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        self.person.input(watch)
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.injected_failure()?;
        let Some(covers) = &self.covers else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "this desktop cannot say which window shows at a point",
            ));
        };
        let listed = self.scripted.iter().find(|(w, _)| w.handle == window);
        let (listed, _) = listed.ok_or_else(|| {
            Error::new(
                ErrorCode::StaleRef,
                format!("no window has the handle {}", window.0),
            )
        })?;
        Ok(listed.bounds.holds(x, y) && !covers.iter().any(|cover| cover.holds(x, y)))
    }
}
