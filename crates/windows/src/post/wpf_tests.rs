//! Text and keys for a field of a WPF window: what is refused before any of
//! it is posted, and that every character has a post of its own. Nothing here
//! asks an app anything.

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use windows::Win32::UI::Accessibility::{
    UIA_ComboBoxControlTypeId, UIA_CustomControlTypeId, UIA_EditControlTypeId,
    UIA_WindowControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_CHAR, WM_KEYDOWN, WM_KEYUP};

use super::keys::{pressed, typed};
use super::wpf::{each, no_list, parts, window};

fn key(key: NamedKey) -> Vec<super::Message> {
    pressed(Key::Named(key)).expect("it has a code").to_vec()
}

#[test]
fn each_character_and_each_key_is_a_part() {
    let text = typed("aé😀b").expect("it is text");
    let units: Vec<Vec<usize>> = parts(&text)
        .iter()
        .map(|part| part.iter().map(|one| one.1).collect())
        .collect();
    let halves = vec![0xD83D, 0xDE00];
    assert_eq!(units, [vec![0x61], vec![0xE9], halves, vec![0x62]]);

    let tab = key(NamedKey::Tab);
    let whole = parts(&tab);
    assert_eq!(whole.len(), 1);
    let kinds: Vec<u32> = whole[0].iter().map(|one| one.0).collect();
    assert_eq!(kinds, [WM_KEYDOWN, WM_KEYUP]);
    assert!(parts(&[]).is_empty());
}

#[test]
fn a_key_that_presses_a_button_of_the_window_is_refused_and_so_is_a_tab_in_a_text() {
    let texts = ["\n", "a\nb", "one\r", "a\tb"].map(|text| typed(text).expect("it is laid out"));
    let keys = [NamedKey::Enter, NamedKey::Escape].map(key);
    for messages in texts.into_iter().chain(keys) {
        let refused = each(&messages, |_| panic!("a part of {messages:?} was posted"));
        let refused = refused.expect_err("it is not posted there");
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("Nothing was posted"), "{refused}");
        assert!(refused.message.contains("`set #N \"text\"`"), "{refused}");
    }
    for named in [NamedKey::Tab, NamedKey::Backspace, NamedKey::Home] {
        let mut posted = 0;
        let ran = each(&key(named), |_| {
            posted += 1;
            Ok(())
        });
        assert_eq!((ran, posted), (Ok(()), 1), "{named:?}");
    }
}

#[test]
fn a_key_that_presses_something_is_refused_for_the_window_itself() {
    for named in [NamedKey::Enter, NamedKey::Space, NamedKey::Escape] {
        let refused = window(&key(named)).expect_err("it would press what has the keyboard");
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("`click #N`"), "{refused}");
    }
    for named in [NamedKey::Tab, NamedKey::Home, NamedKey::PageDown] {
        assert_eq!(window(&key(named)), Ok(()), "{named:?}");
    }
}

#[test]
fn a_text_that_stops_part_way_says_how_much_was_posted() {
    let text = typed("abcd").expect("it is text");
    let stops = |at: usize| {
        let mut posted = Vec::new();
        let ran = each(&text, |part| {
            if posted.len() == at {
                return Err(Error::new(ErrorCode::StaleRef, "it is gone"));
            }
            assert_eq!(part[0].0, WM_CHAR);
            posted.push(part[0].1);
            Ok(())
        });
        (ran.expect_err("it stops"), posted)
    };
    let (first, posted) = stops(0);
    assert_eq!((first.message.as_str(), posted.len()), ("it is gone", 0));
    let (third, posted) = stops(2);
    assert_eq!(third.code, ErrorCode::StaleRef);
    assert!(third.message.contains("the first 2 characters"), "{third}");
    assert!(third.message.contains("it is gone"), "{third}");
    assert_eq!(posted, [0x61, 0x62]);
}

#[test]
fn the_field_of_a_combo_box_gets_no_keys() {
    let (field, window) = (UIA_EditControlTypeId, UIA_WindowControlTypeId);
    // As in a cell of a table that is being written.
    assert_eq!(no_list(&[field, UIA_CustomControlTypeId, window]), Ok(()));
    let refused = no_list(&[field, UIA_ComboBoxControlTypeId, window]);
    let refused = refused.expect_err("text chooses an option there");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("`set #N \"text\"`"), "{refused}");
}
