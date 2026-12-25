//! One scripted window and the helpers the session tests share.

use super::{BatchResult, Session};
use crate::actions::{Command, parse_batch};
use crate::config::{Actions, Limits};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Capabilities, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{ElementHandle, Platform, RawElement, Window, WindowHandle};
use crate::safety::RiskRules;

pub(super) const WINDOW: WindowHandle = WindowHandle(7);
pub(super) const MODES: [Mode; 4] = [Mode::DryRun, Mode::Background, Mode::Auto, Mode::Drive];
/// What a `scroll` with no amount turns by in these tests. Not the default,
/// so they show the session takes it from its settings.
pub(super) const SCROLL: u32 = 4;

pub(super) fn node(
    id: u64,
    role: Role,
    name: &str,
    bounds: Option<(i32, i32, u32, u32)>,
) -> RawElement {
    let mut node = RawElement::new(handle(id), role, name);
    node.bounds = bounds.map(|(x, y, width, height)| Bounds {
        x,
        y,
        width,
        height,
    });
    node
}

/// The handle behind `#id`: ten times the id, so the two cannot be mixed up.
pub(super) fn handle(id: u64) -> ElementHandle {
    ElementHandle(id * 10)
}

/// The window every test acts on:
///
/// ```text
/// #1 window  "Mail"
/// #2 button  "Save draft"  press               middle 140,210
/// #3 button  "Send"        press               middle 240,210
/// #4 field   "To"          focus, set value    middle 200,115, focused
/// #5 button  "Archive"     press, disabled     middle 340,210
/// #6 list    "Inbox"       scroll              middle -250,350
/// #7 text    "3 unread"    no action, no place on screen
/// #8 field   "Password"    focus, set value, password
/// ```
pub(super) fn tree() -> RawElement {
    let press = Capabilities {
        press: true,
        ..Capabilities::default()
    };
    let edit = Capabilities {
        focus: true,
        set_value: true,
        ..Capabilities::default()
    };
    let mut save = node(2, Role::Button, "Save draft", Some((100, 200, 80, 20)));
    save.capabilities = press;
    let mut send = node(3, Role::Button, "Send", Some((200, 200, 80, 20)));
    send.capabilities = press;
    let mut to = node(4, Role::TextField, "To", Some((100, 100, 200, 30)));
    to.capabilities = edit;
    to.state.focused = true;
    let mut archive = node(5, Role::Button, "Archive", Some((300, 200, 80, 20)));
    archive.capabilities = press;
    archive.state.enabled = false;
    // On a monitor left of the main one.
    let mut inbox = node(6, Role::List, "Inbox", Some((-400, 300, 300, 100)));
    inbox.capabilities.scroll = true;
    let unread = node(7, Role::Text, "3 unread", None);
    let mut password = node(8, Role::TextField, "Password", Some((100, 140, 200, 30)));
    password.capabilities = edit;
    password.state.password = true;

    let mut root = node(1, Role::Window, "Mail", Some((-400, 0, 1200, 600)));
    root.children = vec![save, send, to, archive, inbox, unread, password];
    root
}

/// `tree()` with one change made to the element called `name`.
pub(super) fn tree_with(name: &str, change: impl FnOnce(&mut RawElement)) -> RawElement {
    let mut root = tree();
    let found = root.children.iter_mut().find(|child| child.name == name);
    change(found.expect("the fixture tree has an element with this name"));
    root
}

/// `tree()` with keyboard focus on the element called `name` and on no
/// other. An empty name leaves no element focused.
pub(super) fn tree_focused_on(name: &str) -> RawElement {
    let mut root = tree();
    for child in &mut root.children {
        child.state.focused = child.name == name;
    }
    root
}

/// The fixture window as the platform lists it: in front, and wide enough
/// to reach onto the monitor on the left, so it holds every element of
/// `tree()` that has a place on screen.
pub(super) fn window() -> Window {
    Window {
        handle: WINDOW,
        app: "Mail".to_owned(),
        title: "Inbox".to_owned(),
        bounds: Bounds {
            x: -400,
            y: 0,
            width: 1200,
            height: 600,
        },
        focused: true,
    }
}

/// Puts `tree` on the fixture window's screen, in place of what was there.
pub(super) fn show(fake: &mut FakePlatform, tree: RawElement) {
    fake.set_window(window(), tree);
}

pub(super) fn fake_with(tree: RawElement) -> FakePlatform {
    let mut fake = FakePlatform::new();
    show(&mut fake, tree);
    fake
}

pub(super) fn fake() -> FakePlatform {
    fake_with(tree())
}

pub(super) fn rules() -> RiskRules {
    let list = |items: &[&str]| -> Vec<String> { items.iter().map(|&item| item.into()).collect() };
    RiskRules::new(&list(&["send", "delete"]), &list(&["alt+f4"]), &[]).unwrap()
}

/// A session on the fixture window with `limits`, whose `wait` sleeps for
/// real.
pub(super) fn session_with(mode: Mode, limits: Limits) -> Session {
    let actions = Actions {
        scroll_amount: SCROLL,
    };
    Session::new(WINDOW, mode, rules(), limits, actions)
}

/// A session on the fixture window whose `wait` returns at once.
pub(super) fn session(mode: Mode) -> Session {
    session_with(mode, Limits::default()).with_pause(|_| {})
}

pub(super) fn batch(lines: &str) -> Vec<Command> {
    parse_batch(lines, 100).unwrap()
}

/// Observes, then runs `lines` against that snapshot in a new session.
pub(super) fn run(mode: Mode, platform: &mut dyn Platform, lines: &str) -> BatchResult {
    let mut session = session(mode);
    let (number, _) = session.observe(platform).unwrap();
    session.run(platform, number, &batch(lines)).unwrap()
}

/// Observes `tree()`, puts `now` on the screen, then runs `lines` against
/// the snapshot: the screen changed after it was read.
pub(super) fn run_after_change(
    mode: Mode,
    now: RawElement,
    lines: &str,
) -> (BatchResult, FakePlatform) {
    let mut fake = fake();
    let mut session = session(mode);
    let (number, _) = session.observe(&mut fake).unwrap();
    show(&mut fake, now);
    let result = session.run(&mut fake, number, &batch(lines)).unwrap();
    (result, fake)
}

/// The code the batch stopped with. None when every line ran.
pub(super) fn stop_code(result: &BatchResult) -> Option<ErrorCode> {
    result.stopped.as_ref().map(|stop| stop.error.code)
}

/// Makes the first thing the next `observe`, or the next line of a batch,
/// asks of the platform fail with `error`. An acting mode looks at the stop
/// key before either, and that look goes through. (It looks once more when
/// a line has passed its checks, after what fails here.)
pub(super) fn fail_after_the_stop_key(fake: &mut FakePlatform, mode: Mode, error: Error) {
    let looks = match mode {
        Mode::DryRun | Mode::Guide => 0,
        Mode::Background | Mode::Auto | Mode::Drive => 1,
    };
    fake.fail_after(looks, error);
}
