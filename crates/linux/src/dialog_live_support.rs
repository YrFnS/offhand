//! What the display tests of the question window share: a question put on
//! a thread, a window manager, and the reads of the window. The tests are in
//! `dialog_live_tests`.
//!
//! The question window on a real X server, with and without a window
//! manager. Ignored by default; `platform_tests` says how to run them. Under
//! a virtual server only XTEST and `SendEvent` can click, which are the two
//! ways that must not answer, so no test here says yes: what a person's
//! click does is `crates/linux/tests/dialog.rs`. They post input to the
//! virtual server only, and need `openbox`.

use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use offhand_core::error::Error;
use offhand_core::platform::{Answer, Platform};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ButtonPressEvent, ButtonReleaseEvent,
    ConnectionExt as _, CreateWindowAux, EventMask, ImageFormat, InputFocus, MOTION_NOTIFY_EVENT,
    MapState, Window as Id, WindowClass,
};

use crate::LinuxPlatform;
use crate::capture_tests::done;
use crate::dialog::MARK;
use crate::dialog_paint::buttons;
use crate::input::fake;
use crate::platform_tests::{PATIENCE, Started, start_with, wait_for};
use crate::x11::Desktop;

pub(crate) type Asked = JoinHandle<(Result<Answer, Error>, Duration)>;

/// `question` put to the person on a thread of its own, and how long the
/// call took.
pub(crate) fn ask(question: &str, wait: Duration) -> Asked {
    let question = question.to_owned();
    thread::spawn(move || {
        let mut platform = wait_for(|| LinuxPlatform::new(PATIENCE).ok()).expect("a platform");
        let began = Instant::now();
        let answer = platform.confirm(&question, wait);
        (answer, began.elapsed())
    })
}

/// A connection of the test's own. A server that has just lost a client
/// (the window manager of the test before) once reset the first connection
/// after it, so a refused one is tried again.
pub(crate) fn reach() -> Desktop {
    wait_for(|| Desktop::open(PATIENCE).ok()).expect("a connection of the test's own")
}

/// A window manager, stopped when the value is dropped.
pub(crate) struct Wm {
    _started: Started,
}

/// Waits for the display to have no window manager, as it has once the
/// one the test before started has ended.
pub(crate) fn unmanaged(own: &Desktop) {
    let none = wait_for(|| (!managed(own)).then_some(()));
    none.expect("this test needs a display with no window manager");
}

pub(crate) fn managed(own: &Desktop) -> bool {
    let attributes = own
        .conn()
        .get_window_attributes(own.root)
        .expect("a request");
    let masks = attributes
        .reply()
        .expect("the server answers")
        .all_event_masks;
    masks.contains(EventMask::SUBSTRUCTURE_REDIRECT)
}

impl Drop for Wm {
    fn drop(&mut self) {
        _ = self._started.0.kill();
        _ = self._started.0.wait();
        // A stopped window manager leaves its list of windows on the root
        // window, and the next test would take the display for a managed
        // one and open its window before a window manager is there (as
        // `platform_tests::Manager` does, this takes the list away).
        let listed = ["-root", "-remove", "_NET_CLIENT_LIST"];
        _ = std::process::Command::new("xprop").args(listed).status();
    }
}

impl Wm {
    pub(crate) fn start(own: &Desktop) -> Self {
        unmanaged(own);
        let wm = Self {
            _started: start_with("openbox", &[]),
        };
        wait_for(|| managed(own).then_some(())).expect("openbox takes the root window");
        // Its first windows are managed once it has set up its hints.
        sleep(Duration::from_millis(300));
        wm
    }
}

/// The question window, when it is there and shown: the window with the
/// mark, found in the root's children or inside the frame a window
/// manager gave it.
pub(crate) fn dialog(own: &Desktop) -> Option<Id> {
    let conn = own.conn();
    let mark = conn
        .intern_atom(true, MARK.as_bytes())
        .ok()?
        .reply()
        .ok()?
        .atom;
    if mark == x11rb::NONE {
        return None;
    }
    let tree = conn.query_tree(own.root).ok()?.reply().ok()?;
    let mut candidates = tree.children.clone();
    for child in &tree.children {
        if let Some(inner) = conn.query_tree(*child).ok().and_then(|c| c.reply().ok()) {
            candidates.extend(inner.children);
        }
    }
    candidates.into_iter().find(|window| {
        let marked = own.property(*window, mark, 1).ok().flatten();
        let shown = conn
            .get_window_attributes(*window)
            .ok()
            .and_then(|a| a.reply().ok());
        marked.is_some_and(|read| read.type_ != x11rb::NONE)
            && shown.is_some_and(|attributes| attributes.map_state == MapState::VIEWABLE)
    })
}

/// The corner of `window` on the screen and its size, once two looks a
/// tenth of a second apart agree.
pub(crate) fn placed(own: &Desktop, window: Id) -> (i32, i32, i32, i32) {
    let conn = own.conn();
    let look = || {
        let at = conn
            .translate_coordinates(window, own.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let size = conn.get_geometry(window).ok()?.reply().ok()?;
        Some((
            at.dst_x.into(),
            at.dst_y.into(),
            size.width.into(),
            size.height.into(),
        ))
    };
    let mut last = None;
    wait_for(|| {
        let now = look();
        let same = now.is_some() && now == last;
        last = now;
        sleep(Duration::from_millis(100));
        same.then_some(())
    })
    .expect("the window settles");
    last.expect("a place")
}

/// The window's pixels as rows of dark and light, once something is drawn.
pub(crate) fn ink(own: &Desktop, window: Id) -> Vec<Vec<bool>> {
    let (_, _, width, height) = placed(own, window);
    let conn = own.conn();
    let read = || {
        let asked = conn.get_image(
            ImageFormat::Z_PIXMAP,
            window,
            0,
            0,
            u16::try_from(width).ok()?,
            u16::try_from(height).ok()?,
            !0,
        );
        let image = asked.ok()?.reply().ok()?;
        let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        assert_eq!(image.data.len(), w * h * 4, "32 bits to the pixel");
        let rows = image.data.chunks(w * 4).map(|row| {
            row.chunks(4)
                .map(|px| px[..3].iter().all(|channel| *channel < 128))
                .collect()
        });
        Some(rows.collect::<Vec<Vec<bool>>>())
    };
    wait_for(|| read().filter(|rows| rows.iter().flatten().any(|dark| *dark)))
        .expect("the window is drawn")
}

/// The root of the screen the window is a part of: a window manager's
/// frame, or the window itself.
pub(crate) fn top(own: &Desktop, window: Id) -> Id {
    let conn = own.conn();
    let mut at = window;
    loop {
        let tree = conn
            .query_tree(at)
            .expect("a request")
            .reply()
            .expect("an answer");
        if tree.parent == own.root || tree.parent == 0 {
            return at;
        }
        at = tree.parent;
    }
}

/// A click of XTEST at the middle of `button` (0 is No, 1 is Yes) of
/// `window`, in the one way the server gives XTEST: from the device of its
/// own.
pub(crate) fn xtest_click(own: &Desktop, window: Id, button: usize) {
    let (x, y, width, height) = placed(own, window);
    let rect = buttons(width, height)[button];
    let (x, y) = (x + rect.x + rect.width / 2, y + rect.y + rect.height / 2);
    let at = |value: i32| i16::try_from(value).expect("on the screen");
    fake(own, MOTION_NOTIFY_EVENT, 0, at(x), at(y)).expect("a move");
    fake(own, BUTTON_PRESS_EVENT, 1, at(x), at(y)).expect("a press");
    fake(own, BUTTON_RELEASE_EVENT, 1, at(x), at(y)).expect("a release");
}

/// A press and a release that look like the person's, sent to the window
/// by `SendEvent` as a program may send them to any window.
pub(crate) fn sent_click(own: &Desktop, window: Id, button: usize) {
    let (_, _, width, height) = placed(own, window);
    let rect = buttons(width, height)[button];
    let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let at = |value: i32| i16::try_from(value).expect("in the window");
    let press = ButtonPressEvent {
        response_type: BUTTON_PRESS_EVENT,
        detail: 1,
        sequence: 0,
        time: 0,
        root: own.root,
        event: window,
        child: 0,
        root_x: at(x),
        root_y: at(y),
        event_x: at(x),
        event_y: at(y),
        state: 0u8.into(),
        same_screen: true,
    };
    let release = ButtonReleaseEvent {
        response_type: BUTTON_RELEASE_EVENT,
        ..press
    };
    for event in [press, release] {
        done(
            own.conn()
                .send_event(false, window, EventMask::NO_EVENT, event),
        );
    }
    own.conn()
        .get_input_focus()
        .expect("a request")
        .reply()
        .expect("an answer");
}

/// A window of the test's own that has the keyboard, under a window
/// manager that gives it to a new window.
pub(crate) fn typing_window(own: &Desktop) -> Id {
    let conn = own.conn();
    let window = conn.generate_id().expect("an id");
    let look = CreateWindowAux::new().background_pixel(0x0033_cc33);
    let class = WindowClass::INPUT_OUTPUT;
    done(conn.create_window(0, window, own.root, 20, 20, 200, 120, 0, class, 0, &look));
    done(conn.map_window(window));
    // The window manager gives a new window the keyboard; where it did
    // not, ask for it once the window is shown.
    let keyboard = wait_for(|| {
        if focus(own) == window {
            return Some(());
        }
        _ = conn.set_input_focus(InputFocus::POINTER_ROOT, window, 0u32);
        sleep(Duration::from_millis(50));
        None
    });
    keyboard.expect("the window has the keyboard");
    window
}

pub(crate) fn focus(own: &Desktop) -> Id {
    let asked = own.conn().get_input_focus().expect("a request");
    asked.reply().expect("an answer").focus
}
