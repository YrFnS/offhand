//! What the input module asks of the server for an event, and, on a real
//! X server, that the events it posts arrive. The last test is ignored by
//! default; `platform_tests` says how to run it and what it needs. It
//! posts real input, so it runs only where `OFFHAND_REQUIRE_DISPLAY` says
//! the display is a virtual one, and puts a window of its own under the
//! pointer first.

use std::time::{Duration, Instant};

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{InputEvent, InputKey, Modifier, Platform};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, EventMask, KeyButMask,
};

use crate::capture_tests::{done, in_front};
use crate::input::{code_of, keycode, keysym, logical, notch, notches, on_screen, physical, rest};
use crate::platform_tests::{PATIENCE, platform, required, turn};
use crate::x11::Desktop;

const fn key(named: NamedKey) -> InputKey {
    InputKey::Key(Key::Named(named))
}

#[test]
fn a_key_has_the_name_the_server_knows_it_by() {
    let name = |key| keysym(key).expect("the key has a name");
    assert_eq!(name(key(NamedKey::Escape)), 0xff1b);
    assert_eq!(name(key(NamedKey::Enter)), 0xff0d);
    assert_eq!(name(key(NamedKey::F(1))), 0xffbe);
    assert_eq!(name(key(NamedKey::F(24))), 0xffd5);
    assert_eq!(name(InputKey::Key(Key::Char('T'))), 0x74);
    assert_eq!(name(InputKey::Key(Key::Char('7'))), 0x37);
    assert_eq!(name(InputKey::Modifier(Modifier::Ctrl)), 0xffe3);
    assert_eq!(name(InputKey::Modifier(Modifier::Meta)), 0xffeb);
}

#[test]
fn a_character_whose_key_depends_on_the_layout_is_no_key() {
    let layout_bound = ['é', '?', 'ب'].map(|c| InputKey::Key(Key::Char(c)));
    let no_such = [0, 25].map(|number| key(NamedKey::F(number)));
    for key in layout_bound.into_iter().chain(no_such) {
        let refused = keysym(key).expect_err("no key of its own");
        assert_eq!(refused.code, ErrorCode::Unsupported, "{key:?}");
    }
}

#[test]
fn a_key_is_one_that_gives_the_name_with_nothing_held() {
    // Two names a key, from the code 8 up: `&` with `1` above it, as a
    // French keyboard has its digits, then `a` with `A` above it.
    let layout = [0x26, 0x31, 0x61, 0x41];
    assert_eq!(code_of(&layout, 2, 8, 0x26), Some(8));
    assert_eq!(code_of(&layout, 2, 8, 0x61), Some(9));
    // Only with shift held: pressed alone the key would give `&`, so it
    // is no key for `1`.
    assert_eq!(code_of(&layout, 2, 8, 0x31), None);
    assert_eq!(code_of(&layout, 2, 8, 0x41), None);
    assert_eq!(code_of(&layout, 2, 8, 0x7a), None);
    assert_eq!(code_of(&layout, 0, 8, 0x26), None);
    // A code past the last one a key can have.
    assert_eq!(code_of(&layout, 2, 255, 0x61), None);
}

#[test]
fn a_swapped_pointer_is_posted_the_other_button() {
    let left = logical(Button::Left);
    assert_eq!(physical(&[1, 2, 3, 4, 5], left), Some(1));
    assert_eq!(physical(&[3, 2, 1, 4, 5], left), Some(3));
    assert_eq!(physical(&[3, 2, 1, 4, 5], logical(Button::Right)), Some(1));
    assert_eq!(
        physical(&[1, 2, 3, 4, 5, 6, 7], notch(Direction::Right)),
        Some(7)
    );
    assert_eq!(physical(&[1, 2, 3], notch(Direction::Up)), None);
}

#[test]
fn a_notch_whose_release_fails_has_its_release_tried_again() {
    use std::cell::Cell;
    let (downs, ups) = (Cell::new(0), Cell::new(0));
    // The first release fails, as a post can; the button is down until one
    // gets through.
    let release = || {
        ups.set(ups.get() + 1);
        if ups.get() == 1 {
            return Err(Error::new(ErrorCode::Io, "the release failed"));
        }
        Ok(())
    };
    let press = || {
        downs.set(downs.get() + 1);
        Ok(())
    };
    let done = notches(1, press, release);
    assert!(done.is_ok(), "a release that gets through owes nothing");
    assert_eq!((downs.get(), ups.get()), (1, 2));
}

#[test]
fn a_notch_whose_release_keeps_failing_says_so_after_trying_twice() {
    let ups = std::cell::Cell::new(0);
    let release = || {
        ups.set(ups.get() + 1);
        Err(Error::new(ErrorCode::Io, "the release failed"))
    };
    let failed = notches(3, || Ok(()), release).expect_err("the release fails");
    assert_eq!(failed.code, ErrorCode::Io);
    assert_eq!(ups.get(), 2, "no later notch is pressed");
}

#[test]
fn a_point_off_the_screen_is_refused() {
    let screen = (800, 600);
    assert_eq!(on_screen(0, 0, screen).expect("a corner"), (0, 0));
    assert_eq!(on_screen(799, 599, screen).expect("a corner"), (799, 599));
    for (x, y) in [(-1, 0), (800, 0), (0, 600), (40_000, 0), (0, i32::MAX)] {
        let refused = on_screen(x, y, screen).expect_err("no such point");
        assert_eq!(refused.code, ErrorCode::Refused, "({x}, {y})");
    }
}

#[test]
fn only_the_press_of_a_button_is_followed_by_a_rest() {
    let down = Duration::from_millis(30);
    for button in [Button::Left, Button::Middle, Button::Right] {
        assert_eq!(rest(&InputEvent::ButtonDown(button), down), down);
    }
    let shift = InputKey::Modifier(Modifier::Shift);
    let others = [
        InputEvent::PointerMove { x: 4, y: 3 },
        InputEvent::ButtonUp(Button::Left),
        InputEvent::Wheel {
            direction: Direction::Down,
            amount: 3,
        },
        InputEvent::KeyDown(shift),
        InputEvent::KeyUp(shift),
        InputEvent::Text("a".to_owned()),
    ];
    for other in others {
        assert!(rest(&other, down).is_zero(), "{other:?}");
    }
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn posted_input_arrives_at_the_server() {
    if !required() {
        println!(
            "NOT VERIFIED: posted input: it goes to the display DISPLAY names, which may be \
             the person's own; set OFFHAND_REQUIRE_DISPLAY on a virtual X server"
        );
        return;
    }
    let _turn = turn();
    let mut platform = platform();
    // Longer than the default, so that it is the setting that is seen.
    let down = Duration::from_millis(80);
    platform.set_button_down(down);
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let conn = own.conn();
    let place = Bounds {
        x: 0,
        y: 0,
        width: 120,
        height: 90,
    };
    let window = in_front(&own, place);
    let presses = ChangeWindowAttributesAux::new().event_mask(EventMask::BUTTON_PRESS);
    done(conn.change_window_attributes(window, &presses));
    let pointer = || {
        let asked = conn.query_pointer(own.root).expect("a request");
        asked.reply().expect("the server says where the pointer is")
    };
    let mut post = |event: InputEvent| platform.input(&event);

    post(InputEvent::PointerMove { x: 40, y: 30 }).expect("the pointer moves");
    assert_eq!((pointer().root_x, pointer().root_y), (40, 30));

    let pressed = Instant::now();
    post(InputEvent::ButtonDown(Button::Left)).expect("a button goes down");
    // Nothing is posted after a press until the button was down a moment.
    assert!(pressed.elapsed() >= down);
    assert!(pointer().mask.contains(KeyButMask::BUTTON1));
    post(InputEvent::ButtonUp(Button::Left)).expect("a button comes up");
    assert!(!pointer().mask.contains(KeyButMask::BUTTON1));

    let wheel = InputEvent::Wheel {
        direction: Direction::Down,
        amount: 3,
    };
    post(wheel).expect("the wheel turns");
    let nothing = InputEvent::Wheel {
        direction: Direction::Up,
        amount: 0,
    };
    post(nothing).expect("no notch is no event");
    // The server sends what the window saw before it answers.
    _ = pointer();
    let mut seen = Vec::new();
    while let Some(event) = conn.poll_for_event().expect("the connection holds") {
        if let Event::ButtonPress(press) = event {
            seen.push(press.detail);
        }
    }
    assert_eq!(seen, [1, 5, 5, 5], "the click, then three notches down");

    let shift = InputKey::Modifier(Modifier::Shift);
    post(InputEvent::KeyDown(shift)).expect("a modifier goes down");
    assert!(pointer().mask.contains(KeyButMask::SHIFT));
    post(InputEvent::KeyUp(shift)).expect("a modifier comes up");
    assert!(!pointer().mask.contains(KeyButMask::SHIFT));

    let escape = key(NamedKey::Escape);
    let code = keycode(&own, escape).expect("the layout has an Escape key");
    let held = || {
        let asked = conn.query_keymap().expect("a request");
        let keys = asked
            .reply()
            .expect("the server says which keys are down")
            .keys;
        keys[usize::from(code / 8)] & (1 << (code % 8)) != 0
    };
    post(InputEvent::KeyDown(escape)).expect("a key goes down");
    assert!(held());
    post(InputEvent::KeyUp(escape)).expect("a key comes up");
    assert!(!held());

    let off = post(InputEvent::PointerMove { x: -1, y: 30 });
    assert_eq!(off.expect_err("no such point").code, ErrorCode::Refused);
    assert_eq!((pointer().root_x, pointer().root_y), (40, 30));
    // Typing is `typing_live_tests`'; a control character types nothing.
    let text = post(InputEvent::Text("\u{1b}".to_owned()));
    assert_eq!(text.expect_err("a key's").code, ErrorCode::Unsupported);
    // The module posts no text itself: the platform lays a text out.
    let text = crate::input::post(&own, &InputEvent::Text("a".to_owned()));
    let text = text.expect_err("the platform's");
    assert_eq!(text.code, ErrorCode::Unsupported);
    assert!(
        text.message.contains("nothing was typed here"),
        "{}",
        text.message
    );
    done(conn.destroy_window(window));
}
