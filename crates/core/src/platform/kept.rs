//! A platform that keeps some apps from the agent: the `[apps]` settings.
//!
//! Every window reaches a session or a command through `windows` or as one
//! that such a window owns, so an app that is kept out is left out here once,
//! and is then in no listing, reading, picture, action or error. What is on
//! the screen beside the windows is refused: a picture of a display, and the
//! keyboard in a window of an app that is kept out.

use std::time::{Duration, Instant};

use super::{
    Ahead, Answer, App, CaptureTarget, Captured, Clipboard, Display, Drawing, ElementAction,
    ElementHandle, InputEvent, MadeBy, Menu, OpenTarget, PersonInput, PersonWatch, Placed,
    Platform, Posted, RawElement, ReadPresses, Started, Window, WindowHandle,
};
use crate::actions::{Key, WindowChange};
use crate::config::{Apps, Watch};
use crate::error::{Error, ErrorCode};
use crate::perception::Bounds;

/// `platform`, with what `apps` keeps from the agent left out. Every method
/// of `Platform` is passed on here, one with a body too (`kept_tests`).
struct Kept {
    on: Box<dyn Platform>,
    apps: Apps,
    /// The windows of the last listing that were left out. A system gives the
    /// number of a closed window to a new one, so a session can hold one.
    away: Vec<WindowHandle>,
}

/// `platform` as the agent may see it: itself when `apps` keeps nothing out.
pub fn keep(platform: Box<dyn Platform>, apps: &Apps) -> Box<dyn Platform> {
    if !apps.any() {
        return platform;
    }
    Box::new(Kept {
        on: platform,
        apps: apps.clone(),
        away: Vec::new(),
    })
}

impl Kept {
    /// The platform, for a call about `window`.
    fn of(&mut self, window: WindowHandle) -> Result<&mut dyn Platform, Error> {
        if self.away.contains(&window) {
            let gone = "the window is gone; observe again";
            return Err(Error::new(ErrorCode::StaleRef, gone));
        }
        Ok(self.on.as_mut())
    }
}

impl Platform for Kept {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        let windows = self.on.windows()?;
        let shown = |window: &Window| self.apps.shows(&window.app);
        let (shown, away): (Vec<_>, Vec<_>) = windows.into_iter().partition(shown);
        self.away = away.iter().map(|window| window.handle).collect();
        Ok(shown)
    }

    fn apps(&mut self) -> Result<Vec<App>, Error> {
        let mut apps = self.on.apps()?;
        apps.retain(|app| self.apps.shows(&app.name));
        Ok(apps)
    }

    /// A display shows menus and messages that no listing of windows holds,
    /// and windows that moved since one, so nothing can be painted over in
    /// time: no picture of one is taken.
    fn capture(&mut self, target: CaptureTarget) -> Result<Captured, Error> {
        match target {
            CaptureTarget::Window(window) => self.of(window)?.capture(target),
            CaptureTarget::Display(_) => Err(Error::new(
                ErrorCode::Refused,
                "the [apps] settings keep apps from the agent, and a picture of a whole display \
                 could show one, so none was taken; take a picture of a window",
            )),
        }
    }

    /// Another program's window may have it, as a file picker's: its name is
    /// asked for before anything of it is read or typed into.
    fn keyboard_in(&mut self, window: WindowHandle) -> Result<WindowHandle, Error> {
        let of = self.of(window)?.keyboard_in(window)?;
        // An owned one is of the app of `window`.
        if of == window || self.on.owned(window)?.contains(&of) {
            return Ok(of);
        }
        if self.windows()?.iter().any(|shown| shown.handle == of) {
            return Ok(of);
        }
        Err(Error::new(
            ErrorCode::Refused,
            "a window of another app has the keyboard, and the [apps] settings do not say that \
             the agent may have that app; the person can close it",
        ))
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.keyboard_in(window)?;
        self.on.focused(window)
    }

    /// An app that is hidden by the name the line gives is refused here. The
    /// platform asks `Apps::opens` about the program that a name starts.
    fn open(&mut self, target: &OpenTarget, names: usize) -> Result<(), Error> {
        match target {
            OpenTarget::App(name) if self.apps.hides(name) => Err(self.apps.kept_out(name)),
            OpenTarget::App(_) | OpenTarget::Address(_) | OpenTarget::Folder(_) => {
                self.on.open(target, names)
            }
        }
    }

    fn started(&self, name: Option<&str>) -> Option<Started> {
        let started = self.on.started(name)?;
        self.apps.shows(&started.app).then_some(started)
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.of(window)?.snapshot(window)
    }

    fn glance(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.of(window)?.glance(window)
    }

    fn moved(&mut self, window: WindowHandle) -> Result<Option<bool>, Error> {
        self.of(window)?.moved(window)
    }

    fn owned(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        self.of(window)?.owned(window)
    }

    fn owners(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        self.of(window)?.owners(window)
    }

    fn popup_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.of(window)?.popup_at(window, x, y)
    }

    fn display_number(&mut self) -> Option<u16> {
        self.on.display_number()
    }

    fn made_by(&mut self, window: WindowHandle) -> MadeBy {
        self.on.made_by(window)
    }

    fn menu(&mut self, window: WindowHandle) -> Result<Menu, Error> {
        self.of(window)?.menu(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.on.element(element)
    }

    fn text(&mut self, element: ElementHandle, most: usize) -> Result<Option<String>, Error> {
        self.on.text(element, most)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.on.act(element, action)
    }

    fn act_in_drive(&mut self, on: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.on.act_in_drive(on, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.on.input(event)
    }

    fn pointer(&mut self) -> Result<(i32, i32), Error> {
        self.on.pointer()
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.on.confirm(question, wait)
    }

    fn ahead(&mut self, window: WindowHandle) -> Option<Ahead> {
        self.on.ahead(window)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.on.presses(key)
    }

    fn read_presses_by(&mut self, reader: &ReadPresses) {
        self.on.read_presses_by(reader);
    }

    fn displays(&mut self) -> Result<Vec<Display>, Error> {
        self.on.displays()
    }

    fn notes(&mut self) -> Vec<String> {
        self.on.notes()
    }

    fn person_input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        self.on.person_input(watch)
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.of(window)?.shows_at(window, x, y)
    }

    fn pictured(&mut self, window: WindowHandle, whole: Bounds) -> Bounds {
        self.on.pictured(window, whole)
    }

    fn element_at(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        self.of(window)?.element_at(window, x, y)
    }

    fn said_at(&mut self, on: WindowHandle, x: i32, y: i32) -> Result<Vec<RawElement>, Error> {
        self.of(on)?.said_at(on, x, y)
    }

    fn shown_to_person(&mut self) -> bool {
        self.on.shown_to_person()
    }

    fn show_to_person(&mut self, watch: &Watch) -> Result<(), Error> {
        self.on.show_to_person(watch)
    }

    fn post(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        self.of(window)?.post(window, what)
    }

    fn page(
        &mut self,
        window: WindowHandle,
        element: ElementHandle,
    ) -> Result<Option<String>, Error> {
        self.of(window)?.page(window, element)
    }

    fn window(&mut self, window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        self.of(window)?.window(window, to)
    }

    fn file_dialog(
        &mut self,
        window: WindowHandle,
        named: Option<&str>,
    ) -> Result<Option<WindowHandle>, Error> {
        self.of(window)?.file_dialog(window, named)
    }

    fn close(&mut self, window: WindowHandle) -> Result<(), Error> {
        self.of(window)?.close(window)
    }

    /// It is the person's and of no window. What a batch did not put there
    /// itself is read after their yes alone (`session::clipboard`), whichever
    /// app it came from.
    fn clipboard(&mut self) -> Result<&mut dyn Clipboard, Error> {
        self.on.clipboard()
    }

    /// It shows the person what the agent does and tells the agent nothing.
    fn draw(&mut self, drawing: &Drawing) -> Result<(), Error> {
        self.on.draw(drawing)
    }

    fn restore_takes_front(&mut self) -> bool {
        self.on.restore_takes_front()
    }
}
