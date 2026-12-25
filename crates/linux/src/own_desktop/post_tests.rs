//! What a window is sent by a post on the agent's own desktop, read back from
//! the title the tests' app gives itself. Which element gets the keys is
//! asked of the accessibility bus, so that part is in `accessible_tests`.

use offhand_core::actions::{Button, Direction, Key, Modifiers, NamedKey};
use offhand_core::error::ErrorCode;
use offhand_core::platform::{DragPart, ElementHandle, Menu, Platform, Posted, WindowHandle};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, PropMode, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::live_app::{DIALOG, Desk, soon};
use super::live_tests::opened;
use super::post::send;
use crate::capture_tests::done;
use crate::platform_tests::{PATIENCE, turn};
use crate::typing::Typing;

/// What the app is called now, once it is `title` or patience runs out.
fn says(desk: &mut Desk, title: &str) {
    let mut now = Vec::new();
    let said = soon(|| {
        now = desk.titles();
        now.iter().any(|now| now == title)
    });
    assert!(said, "{now:?} and not {title:?}");
}

/// Types as `post` does once the element has the keyboard.
fn types(desk: &mut Desk, window: WindowHandle, text: &str) {
    let platform = &mut desk.platform;
    platform.comes_front(window).expect("it comes to the front");
    let typing = Typing::plan(&platform.desktop, &mut platform.lends, text).expect("a layout");
    let pause = platform.typing_pause;
    let typed = typing.post(&platform.desktop, &mut platform.lends, None, pause);
    typed.expect("it is typed");
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn a_click_the_wheel_and_a_drag_go_to_the_window_at_the_point() {
    let _turn = turn();
    let mut desk = Desk::new("own-mouse");
    let window = opened(&mut desk);
    let (left, top) = (window.bounds.x, window.bounds.y);
    let click = |x: i32, y: i32, button| Posted::Click {
        x: left + x,
        y: top + y,
        button,
        double: false,
    };
    let to = window.handle;
    let done_with = |desk: &mut Desk, what: &Posted| desk.platform.post(to, what);
    done_with(&mut desk, &click(10, 20, Button::Left)).expect("a click");
    let mut said = "[1 10,20][up 10,20]".to_owned();
    says(&mut desk, &said);
    let held = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let right = click(30, 40, Button::Right).held(held);
    done_with(&mut desk, &right).expect("a click with Ctrl held");
    said.push_str("[ctrl+3 30,40][up 30,40]");
    says(&mut desk, &said);
    let wheel = Posted::Wheel {
        x: left + 5,
        y: top + 6,
        direction: Direction::Down,
        amount: 2,
    };
    done_with(&mut desk, &wheel).expect("the wheel");
    said.push_str("[5 5,6][up 5,6][5 5,6][up 5,6]");
    says(&mut desk, &said);
    let drag = |x: i32, y: i32, part| Posted::Drag {
        x: left + x,
        y: top + y,
        part,
    };
    for part in [
        drag(1, 2, DragPart::Press),
        drag(50, 60, DragPart::Move),
        drag(70, 80, DragPart::Release),
        drag(3, 4, DragPart::Press),
        drag(3, 4, DragPart::LetGo),
    ] {
        done_with(&mut desk, &part).expect("a part of a drag");
    }
    // Let go of, the button comes up beside the window: at a corner of the
    // screen, which is 800 by 600.
    let beside = if (left, top) == (0, 0) {
        "[up 799,0]"
    } else {
        "[up 0,0]"
    };
    said.push_str(&format!("[1 1,2][up 70,80][1 3,4]{beside}"));
    says(&mut desk, &said);
    // A point where the window does not show gets nothing.
    let outside = click(500, 300, Button::Left);
    let refused = done_with(&mut desk, &outside).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Refused);
    says(&mut desk, &said);
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn text_and_keys_arrive_as_they_were_sent_and_nothing_stays_down() {
    let _turn = turn();
    let mut desk = Desk::new("own-keys");
    let window = opened(&mut desk).handle;
    types(&mut desk, window, "Hello, w\u{f6}rld 5%\n");
    says(&mut desk, "Hello, w\u{f6}rld 5%\n");
    let (ctrl, to) = (
        Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
        ElementHandle(1),
    );
    // Without an element that has the keyboard nothing is sent.
    let key = Key::Char('a');
    let press = Posted::Key { to, key }.held(ctrl);
    let refused = desk.platform.post(window, &press).unwrap_err();
    assert_eq!(refused.code, ErrorCode::StaleRef);
    let platform = &mut desk.platform;
    let enter = Key::Named(NamedKey::Enter);
    for key in [enter, Key::Char('a')] {
        let press = Posted::Key { to, key };
        send(&platform.desktop, &mut platform.lends, &press).expect("a key");
    }
    says(&mut desk, "Hello, w\u{f6}rld 5%\n\na");
    let keys = desk.platform.desktop.conn().query_keymap();
    let keys = keys.expect("a request").reply().expect("the keyboard");
    assert_eq!(keys.keys, [0; 32], "no key is down");
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn a_dialog_stays_over_its_window_and_a_menu_takes_the_keys() {
    let _turn = turn();
    let mut desk = Desk::new("own-dialog");
    let window = opened(&mut desk);
    types(&mut desk, window.handle, "d");
    says(&mut desk, "d");
    let platform = &mut desk.platform;
    let mut owned = Vec::new();
    assert!(soon(|| {
        owned = platform.owned(window.handle).unwrap_or_default();
        !owned.is_empty()
    }));
    assert_eq!(platform.windows().expect("a list").len(), 1, "{DIALOG}");
    let middle = |shift: i32| Posted::Click {
        x: window.bounds.x + 150 + shift,
        y: window.bounds.y + 100,
        button: Button::Left,
        double: false,
    };
    // The dialog is over the middle of its window, whichever is in front.
    for _ in 0..2 {
        let refused = platform.post(window.handle, &middle(0)).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Refused, "{refused:?}");
        platform.post(owned[0], &middle(0)).expect("a click on it");
    }
    platform
        .post(window.handle, &middle(120))
        .expect("beside it");
    let dialog = "[1 50,30][up 50,30]".repeat(2);
    says(&mut desk, &format!("d{dialog}[1 270,100][up 270,100]"));
    let platform = &mut desk.platform;
    assert_eq!(platform.menu(window.handle), Ok(Menu::Closed));
    // A window that no window manager manages, as every toolkit opens a menu.
    let own = platform.own.as_ref().expect("a desktop of its own");
    let other = super::joined(own.number, &own.room, PATIENCE).expect("a connection");
    let conn = other.conn();
    let menu = conn.generate_id().expect("an id");
    let loose = CreateWindowAux::new().override_redirect(1);
    let class = WindowClass::INPUT_OUTPUT;
    done(conn.create_window(0, menu, other.root, 0, 500, 50, 50, 0, class, 0, &loose));
    done(conn.map_window(menu));
    assert_eq!(platform.menu(window.handle), Ok(Menu::Keys));
    let atom = |name: &[u8]| {
        let asked = conn.intern_atom(false, name).expect("a request").reply();
        asked.expect("an atom").atom
    };
    // A tooltip is none.
    let kind = atom(b"_NET_WM_WINDOW_TYPE");
    let tip = [atom(b"_NET_WM_WINDOW_TYPE_TOOLTIP")];
    let replace = PropMode::REPLACE;
    done(conn.change_property32(replace, menu, kind, AtomEnum::ATOM, &tip));
    assert_eq!(platform.menu(window.handle), Ok(Menu::Closed));
}
