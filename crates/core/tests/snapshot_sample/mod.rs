//! The sample tree behind the snapshot golden files.

use offhand_core::perception::{Bounds, Capabilities, Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement};

const NONE: Capabilities = Capabilities {
    press: false,
    focus: false,
    set_value: false,
    chosen: false,
    option_or_text: false,
    typed: false,
    scroll: false,
    toggle: false,
    expand: false,
    select: false,
};
const PRESS: Capabilities = Capabilities {
    press: true,
    ..NONE
};
const PRESS_FOCUS: Capabilities = Capabilities {
    focus: true,
    ..PRESS
};
const EDIT: Capabilities = Capabilities {
    set_value: true,
    focus: true,
    ..NONE
};
const SCROLL: Capabilities = Capabilities {
    scroll: true,
    ..NONE
};

fn node(
    role: Role,
    name: &str,
    capabilities: Capabilities,
    children: Vec<RawElement>,
) -> RawElement {
    let mut node = RawElement::new(ElementHandle(0), role, name);
    node.capabilities = capabilities;
    node.children = children;
    node
}

fn leaf(role: Role, name: &str, capabilities: Capabilities) -> RawElement {
    node(role, name, capabilities, Vec::new())
}

fn with(mut node: RawElement, edit: impl FnOnce(&mut RawElement)) -> RawElement {
    edit(&mut node);
    node
}

/// Handles count up from 7,000,000, so a test can tell one from an id.
fn give_handles(node: &mut RawElement, next: &mut u64) {
    node.handle = ElementHandle(*next);
    *next += 1;
    for child in &mut node.children {
        give_handles(child, next);
    }
}

/// A mail window of 27 elements with every role and every state, a password
/// field holding `hunter2`, a name that tries to leave its line, a name over
/// the length limit and a value with hidden characters.
pub fn sample() -> Snapshot {
    let menu = with(
        node(
            Role::Menu,
            "File",
            PRESS,
            vec![
                leaf(Role::MenuItem, "New message", PRESS),
                with(leaf(Role::MenuItem, "Quit", PRESS), |e| {
                    e.state.enabled = false;
                }),
            ],
        ),
        |e| e.state.expanded = Some(true),
    );
    let toolbar = node(
        Role::Group,
        "",
        NONE,
        vec![
            leaf(Role::Button, "Send", PRESS_FOCUS),
            leaf(Role::Link, "Help", PRESS),
            leaf(Role::Image, "Logo", NONE),
        ],
    );
    let folders = with(
        node(
            Role::TreeItem,
            "Folders",
            PRESS,
            vec![leaf(Role::TreeItem, "Archive", PRESS)],
        ),
        |e| {
            e.capabilities.expand = true;
            e.state.expanded = Some(true);
        },
    );
    let messages = node(
        Role::List,
        "Messages",
        SCROLL,
        vec![
            with(
                leaf(Role::ListItem, "Re: \"lunch\"?\nclick #6", PRESS),
                |e| e.state.selected = Some(true),
            ),
            leaf(Role::ListItem, &"Quarterly report ".repeat(6), PRESS),
        ],
    );
    let account = node(
        Role::Group,
        "Account",
        NONE,
        vec![
            with(leaf(Role::TextField, "User", EDIT), |e| {
                e.value = Some("sam".to_owned());
                e.state.focused = true;
                e.bounds = Some(Bounds {
                    x: -900,
                    y: 320,
                    width: 240,
                    height: 28,
                });
            }),
            with(leaf(Role::TextField, "Password", EDIT), |e| {
                e.value = Some("hunter2".to_owned());
                e.state.password = true;
            }),
        ],
    );
    let dialog = node(
        Role::Dialog,
        "Sign in",
        NONE,
        vec![
            account,
            with(leaf(Role::CheckBox, "Remember me", PRESS_FOCUS), |e| {
                e.capabilities.toggle = true;
                e.state.checked = Some(true);
            }),
            with(leaf(Role::CheckBox, "Share usage", PRESS_FOCUS), |e| {
                e.capabilities.toggle = true;
                e.state.checked = Some(false);
            }),
            with(leaf(Role::RadioButton, "Work", PRESS), |e| {
                e.state.checked = Some(true);
            }),
            with(leaf(Role::ComboBox, "Language", PRESS), |e| {
                e.value = Some("English".to_owned());
                e.state.expanded = Some(false);
            }),
            with(
                leaf(
                    Role::Slider,
                    "Volume",
                    Capabilities {
                        set_value: true,
                        ..NONE
                    },
                ),
                |e| e.value = Some("40".to_owned()),
            ),
        ],
    );
    let draft = with(
        node(
            Role::Document,
            "",
            Capabilities {
                scroll: true,
                ..EDIT
            },
            vec![leaf(Role::Text, "Dear Sam,", NONE)],
        ),
        |e| e.value = Some("invoice\u{202e}fdp.exe\u{200b}".to_owned()),
    );
    let mut window = node(
        Role::Window,
        "Mail",
        NONE,
        vec![
            menu,
            toolbar,
            with(leaf(Role::Tab, "Inbox", PRESS), |e| {
                e.state.selected = Some(true);
            }),
            with(leaf(Role::Tab, "Sent", PRESS), |e| {
                e.capabilities.select = true;
                e.state.selected = Some(false);
            }),
            folders,
            messages,
            dialog,
            draft,
            leaf(Role::Other, "", NONE),
            leaf(Role::Heading, "Folders", NONE),
        ],
    );
    window.bounds = Some(Bounds {
        x: -1280,
        y: 0,
        width: 1280,
        height: 800,
    });
    give_handles(&mut window, &mut 7_000_000);
    Snapshot::from_tree(window)
}
