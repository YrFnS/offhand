//! Screen text cannot hide a character or break a line.

use offhand_core::safety::RiskRules;
use offhand_core::text::{fold, is_invisible, is_unprintable, printable};

#[test]
fn a_letter_whose_capital_is_two_letters_folds_to_them() {
    assert_eq!(fold("Straße"), "strasse");
    assert_eq!(fold("STRASSE"), "strasse");
}

#[test]
fn every_kind_of_hidden_character_is_invisible() {
    // One from each family: soft hyphen, combining joiner, Mongolian vowel
    // separator, zero width, invisible operator, Hangul filler, variation
    // selector, interlinear annotation, hieroglyph joiner, tag.
    for c in [
        '\u{00ad}',
        '\u{034f}',
        '\u{180e}',
        '\u{200b}',
        '\u{2062}',
        '\u{3164}',
        '\u{fe0f}',
        '\u{fffa}',
        '\u{13430}',
        '\u{e0041}',
    ] {
        assert!(is_invisible(c), "{:x}", u32::from(c));
    }
    for c in ['a', ' ', 'م', '٣', '\u{0600}'] {
        assert!(!is_invisible(c), "{:x}", u32::from(c));
    }
}

#[test]
fn a_unicode_line_break_is_unprintable() {
    for c in ['\u{2028}', '\u{2029}'] {
        assert!(is_unprintable(c));
    }
    assert_eq!(printable("one\u{2028}two"), "one\\u{2028}two");
}

#[test]
fn a_hidden_character_does_not_hide_a_risk_word() {
    let rules = RiskRules::new(&["delete".to_owned()], &[], &[]).expect("the rules are valid");
    for label in ["De\u{2062}lete", "Del\u{fe0f}ete", "Delet\u{e0041}e"] {
        assert_eq!(rules.risky_word(label), Some("delete"), "{label:?}");
    }
}
