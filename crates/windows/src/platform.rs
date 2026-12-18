//! The `Platform` implementation for Windows.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::config::Drive;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, PersonInput, PersonWatch, Platform,
    RawElement, Window, WindowHandle,
};
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND};
use windows::Win32::UI::Accessibility::UIA_E_TIMEOUT;
use windows::core::HRESULT;

use crate::com::ComApartment;
use crate::listed::{Listed, Seen, Verdict};
use crate::person::InputWatch;
use crate::tree::TreeReader;
use crate::watch::Watch;
use crate::window_list;

/// Windows, read and acted on through UI Automation. It belongs to the
/// thread that made it.
///
/// A window handle is the number Windows knows the window by, and Windows
/// gives the number of a closed window to a new one. So `listed` keeps who
/// made each window `windows` listed, and a handle is good only while that
/// process still has the window (`admit`): a handle that no listing gave
/// out, or whose window is gone, names nothing, whatever window has the
/// number now.
///
/// An element handle is a number from a counter that only grows, so no two
/// elements ever share one. `reader` keeps the live element behind every
/// handle of each window's latest snapshot, which is what `act` acts on
/// and `element` reads. The counter starts at 1: the element `focused`
/// returns carries the handle 0, which names no element kept.
pub struct WindowsPlatform {
    reader: TreeReader,
    next_handle: u64,
    timeout: Duration,
    listed: Listed,
    /// The watch on the one key `presses` was last asked about.
    watch: Option<Watch>,
    /// The watch for the person's own mouse and keyboard, while core has
    /// one running: for a drive batch.
    person: Option<InputWatch>,
    /// The wait after each character of a typed text.
    typing_pause: Duration,
    // Last, because fields drop in this order and COM must outlive `reader`.
    _apartment: ComApartment,
}

impl WindowsPlatform {
    /// `timeout` is the longest one request to an app may take, so a hung
    /// app fails a snapshot, a read or an action instead of hanging it. A
    /// snapshot makes a few requests, and more when a window hosts other
    /// processes or is a browser's whose page is still to come
    /// (`set_page_reads`); an action makes two, and a scroll one more for
    /// each step after the first; a read of one element makes two; a read
    /// of the focused element makes one for it and one for each element
    /// above it, then two when it is inside the window asked about; a read
    /// of the element at a point makes the same but for the last, which
    /// is one.
    ///
    /// It also makes the process per-monitor DPI aware (version 2) when
    /// nothing has set an awareness yet, so that window bounds and element
    /// bounds are in the same physical pixels on a scaled display. A
    /// process whose awareness is already set, by its manifest or by an
    /// earlier call, is left as it is, without an error: its window bounds
    /// may then be scaled while element bounds are not. Windows expects the
    /// awareness to be chosen before a process makes its first window, so
    /// make the platform first.
    pub fn new(timeout: Duration) -> Result<Self, Error> {
        crate::dpi::make_aware();
        let start = |error: windows::core::Error| {
            Error::new(
                ErrorCode::Io,
                format!("UI Automation did not start: {}", error.message()),
            )
        };
        let apartment = ComApartment::new().map_err(start)?;
        Ok(Self {
            reader: TreeReader::new(timeout).map_err(start)?,
            next_handle: 1,
            timeout,
            listed: Listed::default(),
            watch: None,
            person: None,
            typing_pause: Duration::from_millis(Drive::default().type_pause_millis.into()),
            _apartment: apartment,
        })
    }

    /// Sets how long typing waits after each character, which is the
    /// setting `drive.type_pause_millis`. A new platform has its default.
    pub const fn set_typing_pause(&mut self, pause: Duration) {
        self.typing_pause = pause;
    }

    /// Sets how a snapshot reads a browser's window while no web page is
    /// in what it read: at most `reads` times, once when that is below 2,
    /// with `pause` before each read after the first. These are the
    /// settings `web.page_reads` and `web.page_pause_millis`, and a new
    /// platform has their defaults. Each of those reads is one request.
    pub const fn set_page_reads(&mut self, reads: u32, pause: Duration) {
        self.reader
            .set_page_reads(crate::tree::PageReads { reads, pause });
    }

    /// Asks UI Automation for the desktop's root element, the one above
    /// every window, and for nothing of it: no child and no name. An error
    /// carries Windows' own words. `offhand doctor` reports the answer.
    pub fn desktop_answers(&self) -> Result<(), Error> {
        let asked = self.reader.desktop();
        asked.map_err(|error| Error::new(ErrorCode::Io, error.message()))
    }

    /// True when UI Automation's `AutoSetFocus` setting was turned off and
    /// reads back as off, so that acting on a window behind the one in
    /// front leaves it behind.
    pub fn acts_behind(&self) -> bool {
        self.reader.auto_set_focus_off()
    }

    /// Fails unless `window` is still the window that was listed under
    /// its handle, and is not offhand's own. One opening of the window's
    /// process answers both.
    ///
    /// offhand's own window, in this process or another, is refused: the
    /// only one offhand makes is the question to the person at the machine,
    /// and a caller that could read it or act on it could answer it.
    fn admit(&self, window: HWND) -> Result<(), Error> {
        let maker = window_list::maker(window);
        if maker.ours() {
            return Err(Error::new(
                ErrorCode::Refused,
                "the window is offhand's own, and offhand neither reads its own windows nor acts \
                 on them",
            ));
        }
        let handle = number(window);
        match self.listed.judge(handle, maker.seen()) {
            Verdict::Same => Ok(()),
            Verdict::Gone => Err(Error::new(
                ErrorCode::StaleRef,
                format!("no window has the handle {handle}; list the windows again"),
            )),
            Verdict::Unknown => Err(Error::new(
                ErrorCode::Io,
                format!(
                    "Windows will not say which process made the window {handle}, so nothing \
                     shows that it is still the window that was listed"
                ),
            )),
        }
    }

    /// The error for a failed read of a window: it closed meanwhile, or
    /// its app did not answer as it should.
    fn snapshot_error(&self, window: HWND, error: &windows::core::Error) -> Error {
        let gone = self.admit(window).err();
        gone.unwrap_or_else(|| self.io_error(error, "read the window"))
    }

    /// The error for a failed read of one element: it is gone, or its app
    /// did not answer as it should.
    fn read_error(&self, error: &windows::core::Error) -> Error {
        use windows::Win32::UI::Accessibility::UIA_E_ELEMENTNOTAVAILABLE;
        if error.code() == HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32) {
            return Error::new(ErrorCode::StaleRef, crate::act::GONE);
        }
        self.io_error(error, "read the element")
    }

    /// The `io` error for a failed request to a window's app. `could_not`
    /// finishes the sentence "UI Automation could not".
    fn io_error(&self, error: &windows::core::Error, could_not: &str) -> Error {
        let message = if error.code() == HRESULT(UIA_E_TIMEOUT as i32) {
            format!(
                "the window's app did not answer within {} ms; it may be busy or hung",
                self.timeout.as_millis()
            )
        } else if error.code() == E_ACCESSDENIED {
            "Windows denied access to the window; if its app runs as administrator, \
             run offhand as administrator too"
                .to_owned()
        } else {
            format!("UI Automation could not {could_not}: {}", error.message())
        };
        Error::new(ErrorCode::Io, message)
    }
}

fn hwnd(window: WindowHandle) -> HWND {
    HWND(window.0 as usize as *mut c_void)
}

#[cfg(test)]
impl WindowsPlatform {
    /// What Windows does when it gives the handle of a closed window to a
    /// new one, which no test can make it do: from here on the window that
    /// has `window`'s number was made by another process than the one
    /// remembered, a later one with the same id.
    pub(crate) fn hand_to_another(&mut self, window: WindowHandle) {
        let Seen::Owned(mut owner) = now(window.0) else {
            panic!("the window is there, and Windows says who made it");
        };
        owner.started -= 1;
        self.listed.relist([(window.0, owner)], now);
    }
}

/// The number a window handle is given out as.
fn number(window: HWND) -> u64 {
    window.0 as usize as u64
}

/// What Windows says right now of the window with the handle `handle`.
fn now(handle: u64) -> Seen {
    window_list::maker(hwnd(WindowHandle(handle))).seen()
}

/// The error for a handle that no window's latest snapshot gave out.
fn unknown(element: ElementHandle) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!(
            "no element has the handle {}; take a new snapshot of its window",
            element.0
        ),
    )
}

impl Platform for WindowsPlatform {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        let listed = window_list::list().map_err(|error| {
            Error::new(
                ErrorCode::Io,
                format!(
                    "Windows could not list the open windows: {}",
                    error.message()
                ),
            )
        })?;
        let owners = listed.iter().filter_map(|(window, seen)| match seen {
            Seen::Owned(owner) => Some((window.handle.0, *owner)),
            // Nothing is remembered of such a window, so `admit` lets no
            // call through to it.
            Seen::Gone | Seen::Unopened => None,
        });
        self.listed.relist(owners, now);
        Ok(listed.into_iter().map(|(window, _)| window).collect())
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        let window = hwnd(window);
        self.admit(window)?;
        self.reader
            .read(window, &mut self.next_handle)
            .map_err(|error| self.snapshot_error(window, &error))
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.admit(hwnd(window))?;
        let focused = self.reader.focused(hwnd(window));
        focused.map_err(|error| self.read_error(&error))
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        let Some((window, _)) = self.reader.live(element) else {
            return Err(unknown(element));
        };
        // An element is of its window: once that window is gone, the
        // element is, whatever window has the number now.
        self.admit(window)?;
        let read = self
            .reader
            .element(element)
            .ok_or_else(|| unknown(element))?;
        read.map_err(|error| self.read_error(&error))
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        let Some((window, live)) = self.reader.live(element) else {
            return Err(unknown(element));
        };
        self.admit(window)?;
        let setting_off = self.reader.auto_set_focus_off();
        self.reader
            .refresh(live)
            .map_err(crate::act::Failed::from)
            .and_then(|fresh| crate::act::perform(&fresh, window, action, setting_off))
            .map_err(|failed| match failed {
                crate::act::Failed::Element(code, why) => Error::new(code, why),
                crate::act::Failed::Os(error) => self.io_error(&error, "act on the element"),
            })
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        let post = || crate::input::post(event, self.typing_pause);
        // A wheel of no notches posts nothing.
        let nothing = matches!(event, InputEvent::Wheel { amount: 0, .. });
        match &self.person {
            // A watch that runs must see what offhand posts go by.
            Some(person) if !nothing => person.posting(post),
            Some(_) | None => post(),
        }
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        let answer = crate::dialog::ask(question, wait);
        // What the person did to answer is not theirs taking over.
        if let Some(person) = &mut self.person {
            person.forget();
        }
        answer
    }

    fn person_input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        match watch {
            PersonWatch::Start { moves } => {
                // One watch at a time: dropping the old one removes its
                // hooks before the new one sets its own.
                self.person = None;
                self.person = Some(InputWatch::start(moves)?);
            }
            PersonWatch::Look => {}
            PersonWatch::End => self.person = None,
        }
        Ok(self.person.as_ref().map(InputWatch::seen))
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        if let Some(watch) = &self.watch
            && watch.key() == key
        {
            return watch.take();
        }
        // Dropping the watch on another key ends its thread.
        self.watch = None;
        self.watch = Some(Watch::start(key)?);
        Ok(Vec::new())
    }

    fn capture(
        &mut self,
        target: offhand_core::platform::CaptureTarget,
    ) -> Result<offhand_core::platform::Captured, Error> {
        use offhand_core::platform::CaptureTarget;
        match target {
            // offhand's own window is refused here too, like every read.
            CaptureTarget::Window(window) => {
                self.admit(hwnd(window))?;
                crate::capture::window(hwnd(window), self.timeout)
            }
            CaptureTarget::Display(number) => crate::capture::display(number),
        }
    }

    fn apps(&mut self) -> Result<Vec<offhand_core::platform::App>, Error> {
        crate::app_list::list()
    }

    fn displays(&mut self) -> Result<Vec<offhand_core::platform::Display>, Error> {
        crate::display_list::list()
    }

    fn open(
        &mut self,
        target: &offhand_core::platform::OpenTarget,
        names: usize,
    ) -> Result<(), Error> {
        crate::open::open(target, names, self.timeout)
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.admit(hwnd(window))?;
        Ok(window_list::shows_at(hwnd(window), x, y))
    }

    fn element_at(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        let window = hwnd(window);
        self.admit(window)?;
        // Where another window is on top, nothing is asked of its app.
        if !window_list::shows_at(window, x, y) {
            return Ok(None);
        }
        let at = self.reader.at(window, x, y);
        at.map_err(|error| self.read_error(&error))
    }
}
