//! The keysym of a character a `type` line types, and what a key gives
//! on its first two levels.

use offhand_core::error::ErrorCode;

use crate::keysym::{NO_SYMBOL, RETURN, TAB, cased, character, is_lent, lent, levels, of, same};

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
    assert_eq!(levels(&[0x61, 0x41], 0), [0x61, 0x41]);
    assert_eq!(levels(&[0x31, 0x21, 0, 0], 0), [0x31, 0x21]);
    assert_eq!(levels(&[0x61, NO_SYMBOL], 0), [0x61, 0x41]);
    assert_eq!(
        levels(&[0x41], 0),
        [0x61, 0x41],
        "lower and upper case of K"
    );
    assert_eq!(levels(&[0xe9, NO_SYMBOL], 0), [0xe9, 0xc9]);
    assert_eq!(levels(&[0x0100_03bb], 0), [0x0100_03bb, 0x0100_039b]);
    // No case: the same on both levels.
    assert_eq!(levels(&[RETURN, NO_SYMBOL], 0), [RETURN, RETURN]);
    assert_eq!(levels(&[0x31], 0), [0x31, 0x31]);
    assert_eq!(levels(&[0x0100_0639], 0), [0x0100_0639, 0x0100_0639]);
    // `ß` in upper case is two letters.
    assert_eq!(levels(&[0xdf], 0), [0xdf, 0xdf]);
    assert_eq!(levels(&[], 0), [NO_SYMBOL, NO_SYMBOL]);
}

#[test]
fn the_second_group_of_a_key_is_its_third_and_fourth_keysym_or_its_first_group_again() {
    // `a A` in the first group and the Arabic sheen in the second, as
    // `us,ara` lists the key.
    let two = [0x61, 0x41, 0x5d4, 0x5f0, NO_SYMBOL];
    assert_eq!(levels(&two, 0), [0x61, 0x41]);
    assert_eq!(levels(&two, 1), [0x5d4, 0x5f0]);
    // One keysym in the second group: both levels, by its case.
    assert_eq!(levels(&[0x31, 0x21, 0x71], 1), [0x71, 0x51]);
    assert_eq!(levels(&[0x31, 0x21, 0x0100_0661, 0], 1), [0x0100_0661; 2]);
    // A key of one group gives the same in the second, however the
    // server lists it.
    assert_eq!(
        levels(&[RETURN, NO_SYMBOL, RETURN, NO_SYMBOL], 1),
        [RETURN; 2]
    );
    assert_eq!(levels(&[0x61, 0x41, NO_SYMBOL, NO_SYMBOL], 1), [0x61, 0x41]);
    assert_eq!(levels(&[0x61, 0x41], 1), [0x61, 0x41]);
    assert_eq!(levels(&[0x61], 1), [0x61, 0x41]);
    assert_eq!(levels(&[], 1), [NO_SYMBOL, NO_SYMBOL]);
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

#[test]
fn a_key_is_still_lent_while_it_lists_the_keysym_as_lent_or_as_the_server_repeats_it() {
    for per in [1, 2, 4, 7] {
        assert!(is_lent(&lent(per, 0xe9), 0xe9), "{per}");
    }
    // The server lists the one group of a key for its second too.
    assert!(is_lent(&[0xe9, 0xe9, 0xe9, 0xe9, NO_SYMBOL], 0xe9));
    // Another keysym, a key of the layout, a key given back and no key.
    assert!(!is_lent(&[0xe9, 0xe9, NO_SYMBOL], 0x61));
    assert!(!is_lent(&[0xe9, 0xc9, NO_SYMBOL], 0xe9));
    assert!(!is_lent(&[0xe9, 0xe9, 0x61], 0xe9));
    assert!(!is_lent(&[NO_SYMBOL; 4], 0xe9));
    assert!(!is_lent(&[NO_SYMBOL; 4], NO_SYMBOL));
    assert!(!is_lent(&[], 0xe9));
}
