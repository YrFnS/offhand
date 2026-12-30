//! Text and keys for an element of a WinUI window: which window they are
//! posted to, each case in which none are, and that every character and
//! every key has an ask and a post of its own, with a read after a
//! character. Nothing here asks an app anything.

use std::cell::{Cell, RefCell};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId, UIA_EditControlTypeId, UIA_GroupControlTypeId,
    UIA_ListItemControlTypeId, UIA_SliderControlTypeId, UIA_TextControlTypeId,
    UIA_WindowControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_CHAR, WM_KEYDOWN, WM_KEYUP};

use super::Message;
use super::keys::{pressed, typed};
use super::winui::{App, Drawn, SITE, each, own_window, taken_by};

const FIELD: UIA_CONTROLTYPE_ID = UIA_EditControlTypeId;
const BUTTON: UIA_CONTROLTYPE_ID = UIA_ButtonControlTypeId;
const XAML: &str = "XAML";

fn window(number: usize) -> HWND {
    HWND(number as *mut _)
}

/// The windows inside one of a WinUI 3 app, as a run listed them.
fn inside() -> Vec<(HWND, String)> {
    let classes = [
        "InputNonClientPointerSource",
        "Microsoft.UI.Content.DesktopChildSiteBridge",
        SITE,
    ];
    let numbered = classes.iter().enumerate();
    numbered
        .map(|(at, class)| (window(at + 1), (*class).to_owned()))
        .collect()
}

/// A field in the main window of a WinUI 3 app.
fn field() -> Drawn {
    Drawn {
        kinds: vec![FIELD, UIA_WindowControlTypeId],
        in_window: true,
        popup: false,
        inside: inside(),
    }
}

fn key(key: NamedKey) -> Vec<Message> {
    pressed(Key::Named(key)).expect("it has a code").to_vec()
}

#[test]
fn the_keys_of_a_field_and_of_a_button_go_to_the_one_window_that_takes_them() {
    assert_eq!(taken_by(XAML, || Ok(field())), Ok(Some((window(3), FIELD))));
    let button = Drawn {
        kinds: vec![BUTTON, UIA_WindowControlTypeId],
        ..field()
    };
    assert_eq!(taken_by(XAML, || Ok(button)), Ok(Some((window(3), BUTTON))));
}

#[test]
fn only_what_xaml_draws_gets_its_keys_this_way() {
    // All of a field of a WinUI window but the framework that draws it.
    for framework in ["WPF", "Chrome", "Win32", "", "xaml", "XAML2"] {
        assert_eq!(taken_by(framework, || Ok(field())), Ok(None), "{framework}");
        let unasked = taken_by(framework, || panic!("more was asked of the element"));
        assert_eq!(unasked, Ok(None), "{framework}");
    }
    let failed = || Err(Error::new(ErrorCode::StaleRef, "it is gone"));
    let failed = taken_by(XAML, failed).expect_err("it could not be read");
    assert_eq!(failed.code, ErrorCode::StaleRef);
}

#[test]
fn an_element_that_a_window_of_its_own_draws_gets_no_keys() {
    let elsewhere = Drawn {
        in_window: false,
        ..field()
    };
    let popup = Drawn {
        popup: true,
        ..field()
    };
    for drawn in [elsewhere, popup] {
        let refused = taken_by(XAML, || Ok(drawn)).expect_err("only the main window's get keys");
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("Nothing was posted"), "{refused}");
    }
}

#[test]
fn no_keys_where_not_one_window_of_winui_takes_them() {
    let another = || (window(4), "Another.InputSite.WindowClass".to_owned());
    let mut two = inside();
    two.push((window(4), SITE.to_owned()));
    let mut with_another = inside();
    with_another.push(another());
    let none = vec![(window(1), "SomeOtherClass".to_owned())];
    for inside in [two, with_another, vec![another()], none, Vec::new()] {
        let told = format!("{inside:?}");
        let drawn = Drawn { inside, ..field() };
        let left = taken_by(XAML, || Ok(drawn)).expect_err("nothing says where a key goes");
        assert_eq!(left.code, ErrorCode::Unsupported, "{told}");
        assert!(left.message.contains("Nothing was posted"), "{left}");
    }
}

#[test]
fn a_combo_box_and_its_field_get_no_keys() {
    let window = UIA_WindowControlTypeId;
    for kinds in [
        vec![FIELD, UIA_ComboBoxControlTypeId, window],
        vec![UIA_ComboBoxControlTypeId, window],
    ] {
        let combo = Drawn { kinds, ..field() };
        let left = taken_by(XAML, || Ok(combo)).expect_err("what a key chooses there was not run");
        assert_eq!(left.code, ErrorCode::Unsupported);
        assert!(left.message.contains("`set #N \"text\"`"), "{left}");
    }
}

#[test]
fn the_window_that_takes_every_controls_keys_gets_none_as_an_element() {
    for class in [SITE, "Another.InputSite.WindowClass"] {
        let left = own_window(class).expect_err("its keys are another control's");
        assert_eq!(left.code, ErrorCode::Unsupported, "{class}");
        assert!(left.message.contains("Nothing was posted"), "{left}");
    }
    for class in ["Edit", "Microsoft.UI.Content.DesktopChildSiteBridge", ""] {
        assert_eq!(own_window(class), Ok(()), "{class}");
    }
}

/// What `each` did for `messages` to an element of `kind` in a window that
/// takes input when `enabled`. The element takes the keyboard in its first
/// `takes` asks and still has it after its first `keeps` characters. Told
/// as "ask" for each ask, each post as the kinds of its messages, and "read"
/// for each read.
fn in_window(
    enabled: bool,
    kind: UIA_CONTROLTYPE_ID,
    messages: &[Message],
    (takes, keeps): (usize, usize),
) -> (Result<(), Error>, Vec<String>) {
    let did = RefCell::new(Vec::new());
    let (asked, read) = (Cell::new(0), Cell::new(0));
    let app = App {
        enabled: &|| enabled,
        take: &|| {
            did.borrow_mut().push("ask".to_owned());
            asked.set(asked.get() + 1);
            match asked.get() <= takes {
                true => Ok(()),
                false => Err(Error::new(
                    ErrorCode::Refused,
                    "it did not take the keyboard",
                )),
            }
        },
        has: &|| {
            did.borrow_mut().push("read".to_owned());
            read.set(read.get() + 1);
            Ok(read.get() <= keeps)
        },
    };
    let ran = each(kind, messages, &app, |part, ask| {
        ask()?;
        let kinds: Vec<&str> = part.iter().map(|one| name(one.0)).collect();
        did.borrow_mut().push(kinds.join("+"));
        Ok(())
    });
    (ran, did.take())
}

fn done(
    kind: UIA_CONTROLTYPE_ID,
    messages: &[Message],
    holds: (usize, usize),
) -> (Result<(), Error>, Vec<String>) {
    in_window(true, kind, messages, holds)
}

#[test]
fn nothing_is_asked_or_posted_in_a_window_behind_a_dialog() {
    let text = typed("ab").expect("it is text");
    for messages in [text, key(NamedKey::Tab)] {
        let (refused, did) = in_window(false, FIELD, &messages, ALWAYS);
        let refused = refused.expect_err("the window takes no input");
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("takes no input"), "{refused}");
        assert!(did.is_empty(), "{did:?}");
    }
}

const ALWAYS: (usize, usize) = (usize::MAX, usize::MAX);

fn name(message: u32) -> &'static str {
    match message {
        WM_CHAR => "char",
        WM_KEYDOWN => "down",
        WM_KEYUP => "up",
        _ => "other",
    }
}

#[test]
fn each_character_has_an_ask_a_post_and_a_read_of_its_own() {
    let text = typed("aé😀").expect("it is text");
    let (ran, did) = done(FIELD, &text, ALWAYS);
    assert_eq!(ran, Ok(()));
    let a = ["ask", "char", "read"];
    let whole = [a, a, ["ask", "char+char", "read"]].concat();
    assert_eq!(did, whole);
}

#[test]
fn each_key_has_an_ask_and_a_post_of_its_own_and_no_read() {
    for named in [NamedKey::Tab, NamedKey::Backspace, NamedKey::Home] {
        let (ran, did) = done(FIELD, &key(named), (usize::MAX, 0));
        assert_eq!(ran, Ok(()), "{named:?}");
        assert_eq!(did, ["ask", "down+up"], "{named:?}");
    }
    let mut two = key(NamedKey::End);
    two.extend(key(NamedKey::Backspace));
    let (_, did) = done(FIELD, &two, (usize::MAX, 0));
    assert_eq!(did, ["ask", "down+up", "ask", "down+up"]);
}

#[test]
fn a_text_stops_after_the_character_that_lost_the_keyboard_and_says_how_many() {
    let text = typed("abcd").expect("it is text");
    let (stopped, did) = done(FIELD, &text, (usize::MAX, 1));
    let stopped = stopped.expect_err("the keyboard was given to another");
    assert_eq!(stopped.code, ErrorCode::Refused);
    assert!(
        stopped.message.contains("the first 2 characters"),
        "{stopped}"
    );
    assert_eq!(did, ["ask", "char", "read", "ask", "char", "read"]);
    let (first, did) = done(FIELD, &text, (usize::MAX, 0));
    let first = first.expect_err("the keyboard was given to another");
    assert!(first.message.contains("the first 1 characters"), "{first}");
    assert_eq!(did, ["ask", "char", "read"]);
}

#[test]
fn nothing_is_posted_for_an_element_that_does_not_take_the_keyboard() {
    let text = typed("abc").expect("it is text");
    let (never, did) = done(FIELD, &text, (0, usize::MAX));
    let never = never.expect_err("it did not take the keyboard");
    assert_eq!(never.code, ErrorCode::Refused);
    assert_eq!(never.message, "it did not take the keyboard");
    assert_eq!(did, ["ask"]);
    let (later, did) = done(FIELD, &text, (2, usize::MAX));
    let later = later.expect_err("it did not take the keyboard");
    assert!(later.message.contains("the first 2 characters"), "{later}");
    assert!(later.message.contains("it did not take"), "{later}");
    let a = ["ask", "char", "read"];
    assert_eq!(did, [&a[..], &a[..], &["ask"][..]].concat());
}

#[test]
fn escape_is_posted_for_nothing_and_enter_only_for_a_button() {
    let texts = ["\n", "a\nb"].map(|text| typed(text).expect("it is laid out"));
    let (enter, escape) = (key(NamedKey::Enter), key(NamedKey::Escape));
    let none = |kind, messages: &[Message]| {
        let (refused, did) = done(kind, messages, ALWAYS);
        let refused = refused.expect_err("a dialog's button would take it");
        assert_eq!(refused.code, ErrorCode::Refused, "{kind:?}");
        assert!(refused.message.contains("Nothing was posted"), "{refused}");
        assert!(did.is_empty(), "{kind:?}: {did:?}");
    };
    let others = [
        FIELD,
        UIA_CheckBoxControlTypeId,
        UIA_ListItemControlTypeId,
        UIA_GroupControlTypeId,
        UIA_TextControlTypeId,
        UIA_SliderControlTypeId,
    ];
    for kind in others {
        texts.iter().for_each(|text| none(kind, text));
        none(kind, &enter);
    }
    none(BUTTON, &escape);
    let space = key(NamedKey::Space);
    let posted = |kind, messages: &[Message]| {
        let (ran, did) = done(kind, messages, (usize::MAX, 0));
        assert_eq!((ran, did), (Ok(()), vec!["ask".into(), "down+up".into()]));
    };
    posted(BUTTON, &enter);
    for kind in others {
        none(kind, &escape);
        posted(kind, &space);
    }
    posted(BUTTON, &space);
}
