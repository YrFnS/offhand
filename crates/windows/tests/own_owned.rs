//! A session's window with the windows it owns, on a desktop of offhand's
//! own: a menu of a classic menu bar and the dialog one of its items opens,
//! read with the window and acted on through a background session.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_owned -- --ignored --nocapture
//! the_help_menu_and_the_about_dialog_of_system_information_are_read_and_acted_on`.
//!
//! The test makes a desktop, opens System Information on it and nowhere
//! else, opens its Help menu, holds that no key, text or click reaches
//! what is behind the open menu, closes the menu, opens it again, chooses
//! the item that tells about the app, reads the dialog and presses its OK.
//! Nothing here posts real input, and
//! nothing comes onto the person's screen but the watch window, in a
//! corner, without which nothing is posted: a thread on the person's
//! desktop reads their window in front and the window that has their
//! keyboard every few milliseconds from before the desktop is made until
//! after it is gone, and both must stay what they were, so a person who
//! changes windows while the test runs fails it. It ends by holding that
//! its System Information ended and its desktop is gone. The element names
//! are the English ones.
//!
//! It fails at its start, with nothing started, when a System Information
//! is running already: `open` refuses to start a second one.

#![cfg(windows)]

mod own_desk;
mod own_input_person;

use std::time::{Duration, Instant};

use offhand_core::actions::{Button, parse_batch};
use offhand_core::config::{Actions, Limits, Watch};
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Filter, Role};
use offhand_core::platform::{Platform, Posted, Window, WindowHandle};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_desk::{desktops, find, in_front, runs, same_front, wait_for};
use own_input_person::watch;

const MENU: &str = "menu in front of the window:\n";
const DIALOG: &str = "dialog in front of the window:\n";

/// A background session on a desktop of offhand's own, with a System
/// Information open there as its window, and the snapshot it last read.
struct Desk {
    platform: WindowsPlatform,
    session: Session,
    window: Window,
    number: u64,
    elements: Vec<Element>,
    text: String,
    front: (usize, u32),
}

impl Desk {
    fn observe(&mut self) {
        let read = self.session.observe(&mut self.platform);
        let (number, snapshot) = read.expect("the window is read");
        let view = snapshot.view(&Filter::default(), &Limits::default());
        self.text = view.expect("no subtree is named").to_text();
        (self.number, self.elements) = (number, snapshot.elements().to_vec());
    }

    /// The first element with `role` whose name starts with `name`.
    fn element(&self, role: Role, name: &str) -> &Element {
        let named = |element: &&Element| element.role == role && element.name.starts_with(name);
        let found = self.elements.iter().find(named);
        found.unwrap_or_else(|| panic!("no {role:?} named {name:?} in:\n{}", self.text))
    }

    /// Runs `click` on that element against the snapshot last read.
    fn click(&mut self, role: Role, name: &str) {
        let line = format!("click #{}", self.element(role, name).id);
        let batch = parse_batch(&line, 10).expect("the line parses");
        let started = Instant::now();
        let ran = self.session.run(&mut self.platform, self.number, &batch);
        let ran = ran.expect("the batch runs");
        assert_eq!(ran.stopped, None, "{line} on {role:?} {name:?}");
        let millis = started.elapsed().as_secs_f64() * 1000.0;
        println!("TIMING: click on {role:?} {name:?}: {millis:.1} ms");
        same_front(self.front);
    }

    /// Runs `lines` against the snapshot last read, and gives the code the
    /// batch stopped with.
    fn run(&mut self, lines: &str) -> Option<ErrorCode> {
        let batch = parse_batch(lines, 10).expect("the lines parse");
        let ran = self.session.run(&mut self.platform, self.number, &batch);
        let stopped = ran.expect("the batch runs").stopped;
        same_front(self.front);
        stopped.map(|stop| stop.error.code)
    }

    /// Observes until `is` holds of the snapshot's text, and says how long
    /// that took.
    fn until(&mut self, what: &str, is: impl Fn(&str) -> bool) {
        let started = Instant::now();
        let held = wait_for(|| {
            self.observe();
            is(&self.text).then_some(())
        });
        assert!(held.is_some(), "{what}:\n{}", self.text);
        let millis = started.elapsed().as_secs_f64() * 1000.0;
        println!("TIMING: {what}: read {millis:.1} ms after the line");
    }

    /// The windows the session's window owns right now.
    fn owned(&mut self) -> Vec<WindowHandle> {
        let owned = self.platform.owned(self.window.handle);
        owned.expect("Windows lists what the window owns")
    }

    /// As many lines of the snapshot's text, from its start.
    fn head(&self, lines: usize) -> String {
        let head: Vec<&str> = self.text.lines().take(lines).collect();
        head.join("\n")
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts System Information on it"]
fn the_help_menu_and_the_about_dialog_of_system_information_are_read_and_acted_on() {
    let (front, watched) = (in_front(), watch());
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let shown = platform.show_own_desktop(&Watch::default());
    shown.expect("the watch window is made");
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let limits = Limits::default();
    let mut session = Session::unbound(Mode::Background, rules, limits, Actions::default())
        .on_desktop(Desktop::Own)
        .expect("background mode takes the desktop");
    let open = parse_batch("open \"System Information\"", 10).expect("the line parses");
    let opened = session.run(&mut platform, 0, &open);
    assert_eq!(opened.expect("the batch runs").stopped, None);
    let is_it = |window: &Window| window.app.eq_ignore_ascii_case("msinfo32");
    let listed = wait_for(|| {
        let windows = platform.windows();
        let windows = windows.expect("the desktop's windows are listed");
        windows.into_iter().find(is_it)
    });
    let window = listed.expect("System Information has a window on the desktop of its own");
    let root = platform.snapshot(window.handle).expect("it is read");
    let help = find(&root, Role::MenuItem, "Help");
    assert!(!help.capabilities.press, "the item offers no press");
    session.bind(window.handle).expect("the session had none");
    let mut desk = Desk {
        platform,
        session,
        window,
        number: 0,
        elements: Vec::new(),
        text: String::new(),
        front,
    };

    // At rest the window owns nothing, and its snapshot has no such line.
    desk.observe();
    assert_eq!(desk.owned(), []);
    assert!(desk.text.starts_with("#1 window"), "{}", desk.head(3));
    assert!(!desk.text.contains(MENU) && !desk.text.contains(DIALOG));
    println!("RAN: at rest, no owned window");

    // The Help item of the menu bar opens its menu.
    desk.click(Role::MenuItem, "Help");
    desk.until("the Help menu is open", |text| text.starts_with(MENU));
    let menu = desk.owned();
    assert_eq!(menu.len(), 1, "the menu is the one window owned");
    println!("RAN: the menu, first in the snapshot:\n{}", desk.head(5));
    let about = desk.element(Role::MenuItem, "About").clone();
    assert!(about.id < 10, "the menu's items come first: #{}", about.id);
    assert!(!about.capabilities.press, "its press does nothing there");
    // What the menu holds is read once: below the window it is left out.
    let abouts = |element: &&Element| element.name == about.name;
    assert_eq!(desk.elements.iter().filter(abouts).count(), 1);

    // The open menu would take a key, a text and a click meant for what
    // is behind it, so none is posted: it stays as it is, and no dialog
    // opens.
    let field = desk.element(Role::TextField, "Find what").id;
    let open = desk.head(4);
    for sent in ["key down", "key enter", "type \"a\""] {
        let lines = format!("focus #{field}\n{sent}");
        assert_eq!(desk.run(&lines), Some(ErrorCode::Refused), "{sent}");
    }
    let click = format!("click #{field}");
    assert_eq!(desk.run(&click), Some(ErrorCode::Refused));
    desk.observe();
    assert_eq!(desk.head(4), open, "the menu is as it was");
    assert_eq!(desk.owned(), menu, "and it is the one window owned");
    let field = desk.element(Role::TextField, "Find what").clone();
    assert_eq!(field.value.as_deref(), Some(""));
    println!("RAN: with the menu open, three key lines and a click were refused");

    // `collapse` on the menu's own line closes it, and nothing was chosen.
    let root = desk.element(Role::Menu, "").clone();
    assert_eq!(root.id, 1, "the menu's root is its first line");
    assert_eq!(root.state.expanded, Some(true));
    assert_eq!(desk.run("collapse #1"), None);
    desk.until("the menu is closed", |text| text.starts_with("#1 window"));
    assert_eq!(desk.owned(), []);
    // With it closed the same text is posted and reaches the field.
    let field = desk.element(Role::TextField, "Find what").id;
    assert_eq!(desk.run(&format!("focus #{field}\ntype \"a\"")), None);
    desk.until("the field has the text", |_| true);
    let field = desk.element(Role::TextField, "Find what").clone();
    assert_eq!(field.value.as_deref(), Some("a"));
    println!("RAN: collapse closed the menu, and the field then took a character");

    // Opened again, choosing the item opens the dialog, and the menu is gone.
    desk.click(Role::MenuItem, "Help");
    desk.until("the Help menu is open again", |text| text.starts_with(MENU));
    let menu = desk.owned();
    assert_eq!(menu.len(), 1, "the menu is the one window owned");
    desk.click(Role::MenuItem, "About");
    desk.until("the About dialog is open", |text| text.starts_with(DIALOG));
    let dialog = desk.owned();
    assert_eq!(dialog.len(), 1, "the dialog is the one window owned");
    assert_ne!(dialog, menu);
    let stale = desk
        .platform
        .snapshot(menu[0])
        .expect_err("the menu closed");
    assert_eq!(stale.code, ErrorCode::StaleRef);
    println!("RAN: the dialog, first in the snapshot:\n{}", desk.head(4));
    let version = desk.element(Role::Text, "Version").clone();
    println!("RAN: the dialog says {:?}", version.name);

    // A click the element offers no action for is posted to the dialog.
    assert!(!version.capabilities.press);
    desk.click(Role::Text, "Version");
    desk.observe();
    assert!(desk.text.starts_with(DIALOG), "the dialog is still open");

    // Its OK button is pressed, and the dialog is gone.
    let ok = desk.element(Role::Button, "OK").clone();
    assert!(ok.capabilities.press, "the button offers a press");
    desk.click(Role::Button, "OK");
    desk.until("the dialog is gone", |text| text.starts_with("#1 window"));
    assert_eq!(desk.owned(), []);

    // Its handle is good for nothing from here on.
    let gone = dialog[0];
    let read = desk.platform.snapshot(gone).expect_err("the dialog closed");
    assert_eq!(read.code, ErrorCode::StaleRef);
    let (x, y) = version.bounds.map_or((0, 0), |at| (at.x, at.y));
    let (button, double) = (Button::Left, false);
    let click = Posted::Click {
        x,
        y,
        button,
        double,
    };
    let posted = desk.platform.post(gone, &click);
    assert_eq!(
        posted.expect_err("no click goes there").code,
        ErrorCode::StaleRef
    );

    // Nothing is left, and the person's desktop was theirs throughout.
    let name = desk.platform.own_desktop();
    let name = name.expect("it has a desktop").to_owned();
    let apps = desk.platform.apps().expect("the desktop's apps are listed");
    let pid = apps.first().expect("System Information runs there").pid;
    drop(desk.platform);
    let ended = wait_for(|| (!runs(pid)).then_some(()));
    assert!(ended.is_some(), "process {pid} outlived the platform");
    let left = wait_for(|| (!desktops().contains(&name)).then_some(()));
    assert!(left.is_some(), "{name} is still in {:?}", desktops());
    let looks = watched.same_throughout();
    same_front(front);
    println!(
        "RAN: Help menu opened, nothing posted behind it, closed with collapse, opened again, \
         About chosen, the dialog read and closed with OK; the person's front window and \
         keyboard focus were the same in {looks} looks"
    );
}
