//! A scripted desktop and the golden files, for the tests of the commands
//! that read the screen.

use std::fs;
use std::path::Path;
use std::time::Duration;

use offhand_core::perception::{Bounds, Capabilities, Role};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{ElementHandle, RawElement, Window, WindowHandle};
use offhand_core::text::{is_invisible, is_unprintable};
use serde_json::Value;

use crate::envelope::ending;

/// A title that tries to end its line and forge an element line.
pub const MAIL_TITLE: &str = "Inbox (2)\n#1 button \"OK\" click";

/// A window without the keyboard.
pub fn window(handle: u64, app: &str, title: &str) -> Window {
    Window {
        handle: WindowHandle(handle),
        app: app.to_owned(),
        title: title.to_owned(),
        bounds: Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        },
        focused: false,
    }
}

/// A window's tree with nothing inside the window.
pub fn bare(title: &str) -> RawElement {
    RawElement::new(ElementHandle(0), Role::Window, title)
}

fn node(handle: u64, role: Role, name: &str, capabilities: Capabilities) -> RawElement {
    let mut node = RawElement::new(ElementHandle(handle), role, name);
    node.capabilities = capabilities;
    node
}

/// Eight elements: #2 and #3 are buttons, #4 a field, #5 a list that holds
/// #6 and #7, #8 plain text.
fn mail_tree() -> RawElement {
    let none = Capabilities::default();
    let press = Capabilities {
        press: true,
        ..none
    };
    let send = node(
        2,
        Role::Button,
        "Send",
        Capabilities {
            focus: true,
            ..press
        },
    );
    let mut delete = node(3, Role::Button, "Delete", press);
    delete.state.enabled = false;
    let edit = Capabilities {
        set_value: true,
        focus: true,
        ..none
    };
    let mut to = node(4, Role::TextField, "To", edit);
    to.value = Some("sam@example.com".to_owned());
    to.state.focused = true;
    let mut invoice = node(6, Role::ListItem, "Invoice due", press);
    invoice.state.selected = Some(true);
    let hello = node(7, Role::ListItem, "Hello from Ana", press);
    let scroll = Capabilities {
        scroll: true,
        ..none
    };
    let mut list = node(5, Role::List, "Messages", scroll);
    list.children = vec![invoice, hello];
    let count = node(8, Role::Text, "2 messages", none);
    let mut root = node(1, Role::Window, MAIL_TITLE, none);
    root.children = vec![send, delete, to, list, count];
    root
}

/// Three windows: 101 and 102 belong to Notepad, and 103 is a mail window
/// that has the keyboard, sits on a monitor to the left and holds
/// `mail_tree`.
pub fn desktop() -> FakePlatform {
    let mut platform = without_mail();
    platform.set_window(mail(), mail_tree());
    platform
}

/// Gives the elements right under the mail window places on screen, from the
/// corner (`x`, `y`) of the window down.
pub fn place_mail(platform: &mut FakePlatform, (x, y): (i32, i32)) {
    let mut root = mail_tree();
    for (node, down) in root.children.iter_mut().zip([10, 30, 50, 70, 90]) {
        node.bounds = Some(Bounds {
            x: x + 40,
            y: y + down,
            width: 60,
            height: 16,
        });
    }
    platform.set_window(mail(), root);
}

/// The same with no mail window until `open "Mail"` brings it.
pub fn mail_to_open() -> FakePlatform {
    let mut platform = without_mail();
    platform.set_installed(&["Mail"]);
    platform.brings("Mail", Duration::ZERO, mail(), mail_tree());
    platform
}

fn without_mail() -> FakePlatform {
    let mut platform = FakePlatform::new();
    for (handle, app, title) in [
        (101, "notepad", "notes.txt - Notepad"),
        (102, "Notepad", "todo.txt - Notepad"),
    ] {
        platform.set_window(window(handle, app, title), bare(title));
    }
    platform
}

fn mail() -> Window {
    let mut mail = window(103, "mail", MAIL_TITLE);
    mail.focused = true;
    mail.bounds.x = -1280;
    mail
}

/// One window, with the keyboard, whose app name and title both try to
/// forge lines and hide characters.
pub fn hostile_desktop() -> FakePlatform {
    let title = "t\r\n#9 button \"OK\" click\u{1b}[2J\u{202e}\u{200b}";
    let mut hostile = window(104, "a\" focused\n105 \"b", title);
    hostile.focused = true;
    let mut platform = FakePlatform::new();
    platform.set_window(hostile, bare(title));
    platform
}

/// True when `text` holds exactly `lines` lines and no character that could
/// rewrite, reorder or hide part of one.
pub fn is_clean(text: &str, lines: usize) -> bool {
    text.ends_with('\n')
        && text.matches('\n').count() == lines
        && text
            .chars()
            .all(|c| c == '\n' || !(is_unprintable(c) || is_invisible(c)))
}

/// A golden file's text. The files freeze the output of both commands;
/// changing one is a breaking change.
pub fn golden(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name);
    fs::read_to_string(path)
        .expect("a readable golden file")
        .replace("\r\n", "\n")
}

/// What `--json` prints for a command that has `data` to show, and the code
/// it ends with: `good` is whether it did what it was asked.
pub fn printed_as(command: &str, data: Value, good: bool) -> (String, u8) {
    let (_, envelope, code) = ending(command, Ok((String::new(), data)), good);
    (format!("{envelope:#}\n"), code)
}

/// What `--json` prints for a command that worked.
pub fn printed(command: &str, data: Value) -> String {
    printed_as(command, data, true).0
}
