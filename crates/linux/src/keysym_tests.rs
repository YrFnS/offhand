//! The keysym of a character a `type` line types, and what a key gives
//! on its first two levels.

use offhand_core::error::ErrorCode;

use crate::keysym::{NO_SYMBOL, RETURN, TAB, cased, character, lent, levels, of, same};

#[test]
fn a_latin1_character_is_named_by_its_code_and_any_other_by_its_unicode_keysym() {
    let name = |c| of(c).expect("a character with a keysym");
    assert_eq!(name('a'), 0x61);
    assert_eq!(name('A'), 0x41);
    assert_eq!(name(' '), 0x20);
    assert_eq!(name('~'), 0x7e);
    assert_eq!(name('\u{a0}'), 0xa0, "a no-break space");
    assert_eq!(name('é'), 0xe9);
    assert_eq!(name('ÿ'), 0xff);
    assert_eq!(name('λ'), 0x0100_03bb, "Greek");
    assert_eq!(name('ع'), 0x0100_0639, "Arabic");
    assert_eq!(name('€'), 0x0100_20ac);
    assert_eq!(
        name('😀'),
        0x0101_f600,
        "outside the Basic Multilingual Plane"
    );
}

#[test]
fn a_line_break_is_return_and_a_tab_is_tab_as_on_windows() {
    assert_eq!(of('\n').expect("a key"), RETURN);
    assert_eq!(of('\r').expect("a key"), RETURN);
    assert_eq!(of('\t').expect("a key"), TAB);
}

#[test]
fn any_other_control_character_is_unsupported_and_named_by_its_escape() {
    for c in ['\u{0}', '\u{8}', '\u{1b}', '\u{7f}', '\u{85}', '\u{9f}'] {
        let refused = of(c).expect_err("a control character");
        assert_eq!(refused.code, ErrorCode::Unsupported, "{c:?}");
        let escape = offhand_core::text::escape(c);
        assert!(refused.message.contains(&escape), "{}", refused.message);
    }
}

#[test]
fn a_keysym_is_read_back_as_its_character() {
    assert_eq!(character(0x61), Some('a'));
    assert_eq!(character(0xe9), Some('é'));
    assert_eq!(character(0x0100_03bb), Some('λ'));
    assert_eq!(character(0x0101_f600), Some('😀'));
    // A key's keysym, nothing, an old Greek keysym and a Unicode keysym
    // below Latin-1's end, which the protocol names otherwise.
    for keysym in [RETURN, NO_SYMBOL, 0x7eb, 0x0100_00e9, 0x0111_0000] {
        assert_eq!(character(keysym), None, "{keysym:#x}");
    }
    assert!(same(RETURN, RETURN));
    assert!(same(0x0100_03bb, 0x0100_03bb));
    assert!(!same(0x7eb, 0x0100_03bb), "an old keysym is not read back");
    assert!(!same(0x61, 0x41));
}

#[test]
fn a_key_that_lists_one_cased_keysym_gives_its_upper_case_with_shift() {
    assert_eq!(levels(&[0x61, 0x41]), [0x61, 0x41]);
    assert_eq!(levels(&[0x31, 0x21, 0, 0]), [0x31, 0x21]);
    assert_eq!(levels(&[0x61, NO_SYMBOL]), [0x61, 0x41]);
    assert_eq!(levels(&[0x41]), [0x61, 0x41], "lower and upper case of K");
    assert_eq!(levels(&[0xe9, NO_SYMBOL]), [0xe9, 0xc9]);
    assert_eq!(levels(&[0x0100_03bb]), [0x0100_03bb, 0x0100_039b]);
    // No case: the same on both levels.
    assert_eq!(levels(&[RETURN, NO_SYMBOL]), [RETURN, RETURN]);
    assert_eq!(levels(&[0x31]), [0x31, 0x31]);
    assert_eq!(levels(&[0x0100_0639]), [0x0100_0639, 0x0100_0639]);
    // `ß` in upper case is two letters.
    assert_eq!(levels(&[0xdf]), [0xdf, 0xdf]);
    assert_eq!(levels(&[]), [NO_SYMBOL, NO_SYMBOL]);
}

#[test]
fn caps_lock_matters_only_to_a_character_with_a_case() {
    for c in ['a', 'Z', 'é', 'λ', 'ß'] {
        assert!(cased(c), "{c}");
    }
    for c in ['1', ' ', '!', 'ع', '😀', '\n'] {
        assert!(!cased(c), "{c}");
    }
}

#[test]
fn a_lent_key_gives_its_keysym_on_both_levels_and_nothing_else() {
    assert_eq!(lent(4, 0xe9), [0xe9, 0xe9, NO_SYMBOL, NO_SYMBOL]);
    assert_eq!(lent(2, 0x0100_0639), [0x0100_0639, 0x0100_0639]);
    assert_eq!(lent(1, 0x61), [0x61]);
    assert_eq!(lent(7, 0x61).len(), 7);
}
