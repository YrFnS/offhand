//! The trait each OS crate implements.

use std::time::{Duration, Instant};

use super::action::ElementAction;
use super::answer::Answer;
use super::cannot;
use super::capture::{CaptureTarget, Captured};
use super::input::InputEvent;
use super::listing::{App, Display};
use super::menu::Menu;
use super::open::{OpenTarget, Started};
use super::person::{PersonInput, PersonWatch};
use super::post::Posted;
use super::tree::{ElementHandle, RawElement};
use super::window::{Placed, Window, WindowHandle};
use crate::actions::{Key, WindowChange};
use crate::config::Watch;
use crate::error::Error;

/// One operating system, as core sees it: it reports facts and performs
/// acts, and decides nothing. Core checks the safety gate and the mode
/// before it calls `act` or `input`, and it calls `focused` and `element`
/// just before, so those checks judge the screen as it is and not as a
/// snapshot remembered it.
///
/// A window handle names the window that `windows` listed under it, and
/// never a later window that the OS gave the same number: once the listed
/// window is gone, a platform fails every use of its handle with
/// `stale_ref`, until a new listing gives the number out again.
///
/// The trait has no `Send` or `Sync` bound: an OS accessibility object can
/// be tied to the thread that made it.
///
/// Every method fails with one of these codes:
/// - `stale_ref`: a handle no longer names a window or element;
/// - `unsupported`: the OS, or this element, cannot do what was asked;
/// - `permission_missing`: the OS has not granted accessibility or input;
/// - `refused`: the window or element belongs to offhand itself, which it
///   neither lists, reads nor acts on, so no caller can answer `confirm`;
/// - `io`: any other OS failure.
///
/// A method with a body here is one that a platform may leave out: the
/// body is that of a platform with nothing to say or to do for it.
pub trait Platform {
    /// Every open top-level window.
    fn windows(&mut self) -> Result<Vec<Window>, Error>;

    /// The element tree of one window, with the window itself as the root.
    /// It ends the life of the handles from that window's earlier snapshot.
    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error>;

    /// Whether what `window` shows on screen reads otherwise than when it
    /// was last read, by `snapshot` or by this call. It ends the life of no
    /// handle. None when nothing of it is on screen, and where a platform
    /// cannot tell for less than a `snapshot` costs, as the body here.
    fn moved(&mut self, window: WindowHandle) -> Result<Option<bool>, Error> {
        let _ = window;
        Ok(None)
    }

    /// The windows `window` owns right now, as the OS reports ownership,
    /// front first: a menu it has open, a dialog its app opened from it,
    /// and what those own in turn. Never a window of another app, one of
    /// the same app that `window` does not own, or one of offhand's. It
    /// only looks. Each handle is good for `snapshot`, `element`, `act`,
    /// `post`, `shows_at` and `window` as a listed window's is, while
    /// `window` still owns that very window, and `stale_ref` after. Until
    /// it is asked again, `snapshot` leaves what these windows hold out of
    /// the tree of `window`.
    fn owned(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        let _ = window;
        Ok(Vec::new())
    }

    /// Which of `window` and the windows it owns, one of another app too, has
    /// the keyboard now: `window` if none has it or a platform cannot tell.
    fn keyboard_in(&mut self, window: WindowHandle) -> Result<WindowHandle, Error> {
        Ok(window)
    }

    /// Whether what shows at the screen point is a menu or a drop-down list
    /// that `window` has open, where `owned` names no such windows: their
    /// elements are in the tree of `window`, and `shows_at` is false there.
    fn popup_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        let _ = (window, x, y);
        Ok(false)
    }

    /// The number of the display these windows are on, where a computer may
    /// have several and one handle names a window on each. None where it
    /// names one window of the whole computer.
    fn display_number(&mut self) -> Option<u16> {
        None
    }

    /// What an open menu does right now to what `window` is sent, a listed
    /// window or one `owned` named: see `Menu`. It only looks. Core asks
    /// before each key and click it sends. On `Menu::Itself`, `collapse`
    /// on the window's root closes the menu and chooses nothing.
    fn menu(&mut self, window: WindowHandle) -> Result<Menu, Error> {
        let _ = window;
        Ok(Menu::Closed)
    }

    /// The element that holds keyboard focus right now, without its
    /// children, when it is inside `window`. None when focus is in another
    /// window or nowhere. Core judges this element and never acts through
    /// the handle it carries.
    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error>;

    /// One element as it is right now, without its children. It fails with
    /// `stale_ref` when the element is gone.
    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error>;

    /// The text the app shows in one element, uncut but for its length: at
    /// least its first `most` characters where it has so many. None when
    /// the app gives the element no such text beside its name and value. It
    /// only reads. It is `refused` when the element or one inside it
    /// `hides_its_text` right now; core asks for none inside such a one.
    fn text(&mut self, element: ElementHandle, most: usize) -> Result<Option<String>, Error> {
        let _ = (element, most);
        Ok(None)
    }

    /// Performs an accessibility action on one element. It leaves the
    /// pointer, the focused window and the clipboard as they were; when the
    /// OS cannot do the action without touching one of them, it fails with
    /// `unsupported` and does nothing.
    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error>;

    /// `act` for a line of drive mode, which may also open a closed list to
    /// look for an option in it: an open one can take the person's mouse
    /// and keyboard. Core asks for this in no other mode, whether a watch
    /// for the person's input runs or not.
    fn act_in_drive(&mut self, on: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.act(on, action)
    }

    /// Posts one raw input event to the desktop.
    fn input(&mut self, event: &InputEvent) -> Result<(), Error>;

    /// Where the pointer is right now, as the screen point
    /// `InputEvent::PointerMove` would send it to. It only looks. Drive
    /// mode starts an eased travel there (see `drive.pointer_speed`);
    /// where it cannot say, the pointer jumps as it does with no easing.
    fn pointer(&mut self) -> Result<(i32, i32), Error> {
        cannot("say where the pointer is")
    }

    /// Shows `question` to the person at the machine in a dialog of the OS
    /// and blocks until they answer or `wait` has passed. The text is shown
    /// as it is: nothing in it becomes markup, a link or a control. The
    /// dialog offers yes and no and nothing else, no is its default, and at
    /// the deadline it closes itself, which is `Answer::TimedOut`. A
    /// platform that cannot show a dialog fails with `unsupported`.
    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error>;

    /// Watches one key of the person's own keyboard. The first call that
    /// names `key` starts the watch and returns nothing. Each call after it
    /// returns the moments the person pressed the key since the call
    /// before, oldest first; a key held down is one press. Naming another
    /// key ends the watch of the first.
    ///
    /// The watch only looks: the key reaches the person's app as it always
    /// did, and nothing is kept of any other key. It returns at once. A
    /// platform that cannot watch `key` fails with `unsupported`.
    ///
    /// No press is dropped silently. A platform holds the presses nobody
    /// has asked about yet, 256 of them or more; when one more arrives than
    /// it holds, the watch is broken for good, and this call and every
    /// later one for the key fail with `io`.
    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error>;

    /// The pixels of one window or one display, as they are right now. A
    /// window is captured as itself, whatever covers it on screen; a
    /// display is captured as the person sees it. It only looks: it posts
    /// no input and leaves the pointer, the focused window and the
    /// clipboard as they were.
    ///
    /// It fails with `unsupported` when the OS will not give the pixels:
    /// the window is minimised, or its app keeps its content out of
    /// captures. A display number that names no display is `stale_ref`.
    fn capture(&mut self, target: CaptureTarget) -> Result<Captured, Error> {
        let _ = target;
        cannot("take a picture of the screen")
    }

    /// Every running app that has a window `windows` lists, one entry for
    /// each process, in the order `windows` first lists a window of each.
    /// It only looks, and gives out no window handle: the handles of an
    /// earlier listing name what they named before.
    fn apps(&mut self) -> Result<Vec<App>, Error> {
        cannot("list the running apps")
    }

    /// Every display of the desktop, in the order of their numbers, which
    /// count from 1 and are the numbers `capture` takes.
    fn displays(&mut self) -> Result<Vec<Display>, Error> {
        cannot("list the displays")
    }

    /// Opens what `target` names, as the person would from the list of
    /// apps, the file manager or the address bar, and returns when the OS
    /// has taken the request: the window may come a moment later. It needs
    /// no window of the session and reads no screen. What opens takes the
    /// keyboard focus, so core calls this in drive mode only, and in
    /// background mode on the agent's own desktop, whose platform starts
    /// the app there and takes nothing from the person: one it cannot is
    /// `unsupported` or `refused`, and not started. One that ended with no
    /// window, maybe handed to another agent's copy, is `refused` too.
    ///
    /// An app is the one `pick` chooses among the names the OS lists the
    /// installed apps under, running or not, and what opens is the very
    /// entry that was picked. A folder is named by its whole path and must
    /// be there. An address goes to the app the OS has for its scheme. The
    /// text of `target` is never run as a command and no shell reads it: an
    /// app's name is only matched, and a folder's path or an address
    /// reaches the app the OS has for it as itself, as one argument where
    /// the platform starts that app (Linux), and never as an option.
    ///
    /// Beside the codes above, it fails with `invalid_command` when the
    /// target names nothing that is there to open: no app or more than
    /// one, or no folder. That error lists `names` app names at most, the
    /// setting `limits.open_names`: the names are read and matched here,
    /// and core is never given them. A file that is not a folder is
    /// `unsupported`, and is not opened.
    fn open(&mut self, target: &OpenTarget, names: usize) -> Result<(), Error> {
        let _ = (target, names);
        cannot("open apps, folders or addresses")
    }

    /// What `open` started on the agent's own desktop when it was asked for
    /// `name`, in any case, or with None what it started last, the browser
    /// that shows an address too. None when it started nothing so, or the
    /// same app by another name than `name` too, and by default.
    fn started(&self, name: Option<&str>) -> Option<Started> {
        let _ = name;
        None
    }

    /// Watches the mouse and the keyboard for input that offhand did not
    /// post: the person's own, or another program's, which no platform
    /// tells from theirs. Core runs the watch while a drive batch runs, in
    /// an auto batch from its first line of real input on, and at no other
    /// time. What counts as input, and what the watch may keep of it, is
    /// said at `PersonWatch`.
    ///
    /// A platform that cannot tell its own input from the person's returns
    /// None from `Start` too, and core then pauses for nobody. One that
    /// can, and whose watch does not start or no longer runs, fails with
    /// `io`.
    fn person_input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        let _ = watch;
        Ok(None)
    }

    /// Whether `window` is the top-level window that shows at the screen
    /// point (`x`, `y`) right now: the one a click there goes to. False
    /// when another top-level window is on top of it there, of another
    /// app or of its own, and when no window is there. It only looks.
    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        let _ = (window, x, y);
        cannot("say which window shows at a point")
    }

    /// The element of `window` at the screen point (`x`, `y`) right now, with
    /// no children: what a click there lands on, as far as the OS says. None
    /// when none of `window` is there. The text of a text field stands for
    /// the field. It only looks. Core judges the element by its role, name,
    /// state and bounds, and never acts through its handle, so a platform
    /// need not read its value, and never reads a password field's.
    fn element_at(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        let _ = (window, x, y);
        cannot("say which element is at a point")
    }

    /// As `element_at`, with what an app says and the platform cannot prove, and
    /// after it what is around it by name: for the second press of a double click.
    fn said_at(&mut self, on: WindowHandle, x: i32, y: i32) -> Result<Vec<RawElement>, Error> {
        Ok(self.element_at(on, x, y)?.into_iter().collect())
    }

    /// Whether the person is shown the agent's own desktop right now. A
    /// platform made for that desktop that shows it to the person, in a
    /// window on theirs, answers true only while that window is there to
    /// be seen at this moment: it exists, is not hidden or minimised, lies
    /// on a display, and what serves it still runs. That it once was shown
    /// is no answer. False on the person's desktop, which they see without
    /// it. It only looks.
    ///
    /// It does not say that nothing covers that window, or that the person
    /// looks at it.
    fn shown_to_person(&mut self) -> bool {
        false
    }

    /// Shows the person the agent's own desktop from now on, in the window
    /// `shown_to_person` speaks of, as `watch` says. It returns once that
    /// window is there to be seen, or with why it is not.
    fn show_to_person(&mut self, watch: &Watch) -> Result<(), Error> {
        let _ = watch;
        cannot("show the person a desktop of the agent's own")
    }

    /// Posts `what` to `window`, or to a window inside it, as messages
    /// addressed to that window: never as input to the desktop, so it
    /// reaches no other window, and the person's pointer, keyboard focus
    /// and front window stay as they are. Core calls this in background
    /// mode on the agent's own desktop only, after the safety gate.
    ///
    /// The mouse goes to the innermost window of `window` at its point (the
    /// moves and release of a drag, to the one that took its press), and is
    /// `refused` where another top-level window shows there, as is the wheel
    /// over a closed list, which it would choose from. Text and a key go to the
    /// window that is the element `to` itself. An element that is drawn by its
    /// parent has no window of its own: its keys go to `window` only where the
    /// platform can show that they reach it, which is where it asks the element
    /// to take the keyboard in that window before each call and reads that it
    /// has it. `refused` when the element does not read so, and `unsupported`
    /// where nothing shows where such a key goes, as is a character or a key
    /// the OS has no message for; nothing of the call was posted then. Core
    /// asks `page` first, and posts for an element of a page only when its
    /// address is one `open` goes to unasked.
    ///
    /// It returns when the OS has queued the messages. The app has not said
    /// that it took them: only a later read of the window shows what they did.
    fn post(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        let _ = (window, what);
        cannot("post input to one window")
    }

    /// The address of the page that draws `element` of `window`, as the
    /// app shows it, when `post` would send the element's keys through
    /// `window` and not to a window that is the element: an element of a
    /// document a browser shows. Empty for such a page that gives no
    /// address. None for every other element. It only reads.
    ///
    /// A browser shows more than web pages as documents: its settings, its
    /// developer tools, a file. Keys posted to those can change the
    /// browser or run script in the page beside them, so core posts none
    /// for a page whose address `open` would not go to unasked.
    fn page(
        &mut self,
        window: WindowHandle,
        element: ElementHandle,
    ) -> Result<Option<String>, Error> {
        let _ = (window, element);
        Ok(None)
    }

    /// `window` as it is right now: minimized, maximized or neither, its
    /// rectangle, and whether it is in front. With `to`, the OS is asked
    /// for that change first, and the answer is what the window reads as
    /// afterwards, never what was asked: an app may refuse a size or take
    /// part of it, and the OS may refuse to bring a window to the front.
    /// Core compares, and reports no change it did not read back.
    ///
    /// A change is asked without waiting on the app, which may hang. The
    /// window is then read until it shows the change or has stopped changing
    /// (`Still`), and for no longer than one request to an app may take.
    ///
    /// `Move` and `Resize` are asked only of a window that is neither
    /// minimized nor maximized, and `Front` only of one that is not
    /// minimized: any other is answered as it is, with nothing asked.
    /// `Move`, `Resize`, `Minimize` and `Restore` leave the pointer, the
    /// keyboard focus and the window in front as they are, but that a
    /// window in front that is minimized hands the front on, as it does
    /// for the person. Where `restore_takes_front` says that a minimized
    /// window comes back in front, the platform may refuse the `Restore`
    /// of one, which core does not ask for on the person's desktop, and
    /// `Front` is asked of a minimized window too and brings it back.
    /// `Maximize` may bring the window forward where the OS
    /// does, so on the person's desktop core asks for it only of a window
    /// in front. `Front` takes the front and the keyboard, so core asks for
    /// it in drive mode only. On the agent's own desktop nothing is in front,
    /// and a platform made for it answers `Front` with `unsupported`.
    fn window(&mut self, window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        let _ = (window, to);
        cannot("move, resize, minimize, maximize or restore a window, or bring it to the front")
    }

    /// Whether this desktop may give a minimized window the front and the
    /// keyboard when it is brought back: true where bringing a window back
    /// is asked of a window manager, which decides that itself. Core then
    /// refuses `Restore` of a minimized window on the person's desktop and
    /// names `window front`, the line that takes the front, and asks
    /// `Front` of a minimized window. It says what the desktop does and
    /// asks nothing of it.
    ///
    /// A platform that has not said is taken for one that may.
    fn restore_takes_front(&mut self) -> bool {
        true
    }
}
