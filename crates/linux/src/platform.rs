//! The `Platform` implementation for Linux on X11.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::config::Drive;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{
    Answer, App, CaptureTarget, Captured, Display, ElementAction, ElementHandle, InputEvent,
    PersonInput, PersonWatch, Platform, RawElement, Window, WindowHandle,
};

use crate::a11y_bus::{self, Named};
use crate::atspi::Node;
use crate::bus::Bus;
use crate::frame::{self, Shown};
use crate::handles::Handles;
use crate::listed::{Owner, Seen, Verdict, judge};
use crate::person::{Person, counts};
use crate::tree::Kept;
use crate::typing::Typing;
use crate::watch::Watch;
use crate::x11::Desktop;
use crate::{act, app_list, capture, display_list, tree, window_list, xwayland};

/// The most elements one read of a window takes. Core asks for the whole
/// tree and cuts what it prints itself, so this only ends the read of an
/// app that never stops listing children.
// shortcut: a window with more elements than this is read up to here and
// nothing says so; make it a setting when a real window is that large.
const ELEMENTS_MOST: usize = 50_000;

/// One X11 desktop, asked through one connection to its server.
///
/// A window handle is the id the X server knows the window by, and the
/// server gives the id of a closed window to a new one. So `listed` keeps
/// the process behind each window of the latest listing, and a handle is
/// good only while that process is still behind the window (`admit`): a
/// handle that listing did not give out, or whose window is gone, names
/// nothing, whatever window has the id now.
pub struct LinuxPlatform {
    desktop: Desktop,
    listed: HashMap<u64, Owner>,
    /// The longest one wait for a bus may take.
    request: Duration,
    /// The handle the next element read gets. No handle is given twice.
    next_element: u64,
    /// What stands behind the handles of each window's latest snapshot.
    handles: Handles,
    /// The watch on the one key `presses` was last asked about.
    watch: Option<Watch>,
    /// The watch on the person's own input, while core runs one.
    person: Option<Person>,
    /// The wait after each typed character.
    typing_pause: Duration,
}

/// The error of a method that waits for a later version.
fn not_yet(what: &str) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!(
            "offhand cannot {what} on Linux yet; it lists windows, apps and displays there, \
             reads a window's elements, one element of it and the one that has the keyboard, \
             acts on an element through accessibility, takes a picture of a window or a display, \
             posts mouse and key input and watches the stop key"
        ),
    )
}

/// The error for an element handle no snapshot gave out, or one whose life
/// has ended.
fn unknown(element: ElementHandle) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!(
            "no snapshot gave out the element handle {}, or it is of an earlier snapshot of its \
             window; observe the window again",
            element.0
        ),
    )
}

/// The error for a handle no window has.
pub(crate) fn gone(handle: u64) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!("no window has the handle {handle}; list the windows again"),
    )
}

impl LinuxPlatform {
    /// Connects to the X server `DISPLAY` names. Where none is named or
    /// none answers, the error says which (`NoDisplay`). `request` is the
    /// longest one wait for the server may take, now and in every later
    /// call, and the longest one for the accessibility bus; a server or a
    /// bus silent for longer is an `io` error.
    pub fn new(request: Duration) -> Result<Self, Error> {
        Ok(Self {
            desktop: Desktop::open(request)?,
            listed: HashMap::new(),
            request,
            next_element: 1,
            handles: Handles::default(),
            watch: None,
            person: None,
            typing_pause: Duration::from_millis(Drive::default().type_pause_millis.into()),
        })
    }

    /// Sets the wait after each character a `Text` types, which is the
    /// setting `drive.type_pause_millis`. A new platform has its default.
    pub const fn set_typing_pause(&mut self, pause: Duration) {
        self.typing_pause = pause;
    }

    /// Fails unless `window` is still the window the latest listing gave
    /// its handle out for.
    fn admit(&self, window: WindowHandle) -> Result<(), Error> {
        let handle = window.0;
        // An X id is 32 bits wide: a larger number is no window's.
        let now = match u32::try_from(handle) {
            Ok(id) => window_list::seen(&self.desktop, id)?,
            Err(_) => Seen::Gone,
        };
        match judge(self.listed.get(&handle).copied(), now) {
            Verdict::Same => Ok(()),
            Verdict::Gone => Err(gone(handle)),
            Verdict::Unknown => Err(Error::new(
                ErrorCode::Io,
                format!(
                    "nothing says which process is behind the window {handle}, so nothing \
                     shows that it is still the window that was listed"
                ),
            )),
        }
    }
}

impl LinuxPlatform {
    /// A connection to the accessibility bus, and the frame of its app that
    /// is `window`, which is admitted first.
    fn frame_of(&self, window: WindowHandle) -> Result<(Bus, Node), Error> {
        self.admit(window)?;
        let handle = window.0;
        let id = u32::try_from(handle).map_err(|_| gone(handle))?;
        let read = window_list::read(&self.desktop, id)?;
        let (shown, maker) = read.ok_or_else(|| gone(handle))?;
        let process = maker.pid.ok_or_else(|| gone(handle))?;
        let shown = Shown {
            title: shown.title,
            inner: shown.bounds,
            outer: window_list::framed(&self.desktop, id, shown.bounds)?,
        };
        let named = Named::read(Some(&self.desktop));
        let (mut bus, _) = a11y_bus::open(&named, self.request)?;
        let frame = frame::find(&mut bus, process, &shown)?;
        Ok((bus, frame))
    }
}

#[cfg(test)]
impl LinuxPlatform {
    /// What the X server does when it gives the id of a closed window to a
    /// new one, which no test can make it do: from here on the window that
    /// has `window`'s id is of another process than the one remembered, a
    /// later one with the same process id.
    pub(crate) fn hand_to_another(&mut self, window: WindowHandle) {
        let owner = self.listed.get_mut(&window.0);
        owner.expect("a window of the latest listing").started -= 1;
    }

    /// The object on the accessibility bus that `element` was given out
    /// for, so that a test can ask the app something of its own.
    pub(crate) fn node_of(&self, element: ElementHandle) -> Option<Node> {
        Some(self.handles.find(element.0)?.1.node.clone())
    }
}

impl Platform for LinuxPlatform {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        let made = window_list::made(&self.desktop)?;
        let owners = made
            .iter()
            .filter_map(|(window, maker)| match maker.seen() {
                Seen::Owned(owner) => Some((window.handle.0, owner)),
                // Nothing is remembered of such a window, so `admit` lets no
                // call through to it.
                Seen::Gone | Seen::Unknown => None,
            });
        self.listed = owners.collect();
        // An element is of its window: once that is gone, so is the element.
        self.handles
            .retain(|window| self.listed.contains_key(&window));
        Ok(made.into_iter().map(|(window, _)| window).collect())
    }

    /// The window's elements, read from its app over the accessibility
    /// bus (AT-SPI). Which of the app's frames the window is, and when
    /// that is refused, is the rule of `frame`.
    // shortcut: each read connects to the bus anew, two or three local
    // handshakes; keep the connection once reads come often enough to
    // show in a timing.
    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        let (mut bus, frame) = self.frame_of(window)?;
        let first = self.next_element;
        let (tree, kept) = tree::read_tree(&mut bus, frame, ELEMENTS_MOST, &mut self.next_element)?;
        self.handles.keep(window.0, first, kept);
        Ok(tree)
    }

    /// The element of the window that says it has the keyboard, read as
    /// `element` reads one, with no handle that names it: core acts through
    /// none it is given here. The search is `tree::read_focused`'s.
    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        let (mut bus, frame) = self.frame_of(window)?;
        let nobody = ElementHandle(0);
        tree::read_focused(&mut bus, frame, ELEMENTS_MOST, nobody)
    }

    /// One element of a window's latest snapshot as its app says it is
    /// now. What the snapshot took for a password field is still one.
    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        let (window, kept) = self
            .handles
            .find(element.0)
            .ok_or_else(|| unknown(element))?;
        self.admit(WindowHandle(window))?;
        let named = Named::read(Some(&self.desktop));
        let (mut bus, _) = a11y_bus::open(&named, self.request)?;
        tree::read_one(&mut bus, kept, element)
    }

    /// One accessibility action on an element of a window's latest
    /// snapshot, as `act` decides it from what the app says of the element
    /// now. It posts no input and leaves the pointer and the clipboard
    /// alone; `Focus` is `unsupported` unless the element's window is the
    /// active one, since taking focus would make it so. `Focus` on a GTK
    /// text field makes GTK select its text, which takes the X PRIMARY
    /// selection (the one a middle click pastes); the CLIPBOARD selection
    /// is never touched. A press that opens a menu or a list is
    /// `unsupported`, as GTK 3 opens those with a grab of the pointer and
    /// the keyboard. An app that does not answer ends the call with `io` at
    /// the limit, and the action may or may not have happened.
    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        let (window, kept) = self
            .handles
            .find(element.0)
            .ok_or_else(|| unknown(element))?;
        let (mut bus, active) = if *action == ElementAction::Focus {
            let (mut bus, frame) = self.frame_of(WindowHandle(window))?;
            let kept = Kept {
                node: frame,
                password: false,
                parent_selects: false,
            };
            let active = tree::read_facts(&mut bus, &kept)?.active();
            (bus, active)
        } else {
            self.admit(WindowHandle(window))?;
            let named = Named::read(Some(&self.desktop));
            (a11y_bus::open(&named, self.request)?.0, false)
        };
        act::perform(&mut bus, kept, action, active)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        // A text is laid out first, with nothing posted: the keys it
        // presses depend on the layout.
        let typed = match event {
            InputEvent::Text(text) => Some(Typing::plan(&self.desktop, text)?),
            InputEvent::PointerMove { .. }
            | InputEvent::ButtonDown(_)
            | InputEvent::ButtonUp(_)
            | InputEvent::Wheel { .. }
            | InputEvent::KeyDown(_)
            | InputEvent::KeyUp(_) => None,
        };
        let posts = typed
            .as_ref()
            .map_or_else(|| counts(event), |typed| Some(typed.posts()));
        // The watch is told first: the server may report the event before
        // this returns.
        let announced = self.person.as_ref().zip(posts);
        let announced = announced.map(|(person, posts)| person.posting(posts));
        let posted = match &typed {
            Some(typed) => typed.post(&self.desktop, self.typing_pause),
            None => crate::input::post(&self.desktop, event),
        };
        if let (Err(_), Some(person), Some(posts)) = (&posted, &self.person, announced) {
            person.retract(posts);
        }
        posted
    }

    fn confirm(&mut self, _: &str, _: Duration) -> Result<Answer, Error> {
        Err(not_yet("ask the person at the machine a question"))
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        if let Some(watch) = &self.watch
            && watch.key() == key
        {
            return watch.take();
        }
        xwayland::refuse(&self.desktop)?;
        // Dropping the watch on another key ends its thread.
        self.watch = None;
        self.watch = Some(Watch::start(key, self.request)?);
        Ok(Vec::new())
    }

    /// The watch on the person's own mouse and keyboard (`person`). One
    /// whose thread has lost the server answers `io` at each `Look` until
    /// `End` or a new `Start`; on XWayland, or a server without XInput
    /// 2.1, `Start` is `unsupported` and no watch runs, so drive mode
    /// refuses.
    fn person_input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        match watch {
            PersonWatch::Start { moves } => {
                // The old watch ends first: two would each hold a thread.
                self.person = None;
                xwayland::refuse(&self.desktop)?;
                let started = Person::start(moves, self.request)?;
                let seen = started.seen()?;
                self.person = Some(started);
                Ok(Some(seen))
            }
            PersonWatch::Look => self.person.as_ref().map(Person::seen).transpose(),
            PersonWatch::End => {
                self.person = None;
                Ok(None)
            }
        }
    }

    /// A window as the server holds it or refused, and a display as the
    /// screen shows it: `capture` says when the pixels of a window can be
    /// had, and what of them its app may not have drawn.
    fn capture(&mut self, target: CaptureTarget) -> Result<Captured, Error> {
        match target {
            CaptureTarget::Window(window) => {
                self.admit(window)?;
                let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
                capture::window(&self.desktop, id)
            }
            CaptureTarget::Display(number) => capture::display(&self.desktop, number),
        }
    }

    fn apps(&mut self) -> Result<Vec<App>, Error> {
        let made = window_list::made(&self.desktop)?;
        let behind = made
            .iter()
            .map(|(window, maker)| (maker.pid, maker.started, window.app.as_str()));
        Ok(app_list::count(behind))
    }

    fn displays(&mut self) -> Result<Vec<Display>, Error> {
        display_list::list(&self.desktop)
    }
}
