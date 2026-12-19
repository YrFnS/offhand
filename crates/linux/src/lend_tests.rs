//! Which spare key is lent next, and which lent keys are kept.

use crate::keysym::{NO_SYMBOL, lent};
use crate::lend::Lends;
use crate::typing::Layout;

const LAMBDA: u32 = 0x0100_03bb;
const AIN: u32 = 0x0100_0639;
const E_ACUTE: u32 = 0xe9;

#[test]
fn the_last_spare_key_that_is_not_lent_is_lent_next() {
    let none = Lends::default();
    assert!(!none.any());
    assert_eq!(none.next(&[15, 17]), Some(17));
    assert_eq!(none.next(&[]), None, "no spare key and none lent");

    let one = Lends::holding(none.with(17, LAMBDA));
    assert!(one.any());
    // A layout read after the lend no longer lists the lent key as spare;
    // one laid out before it still does.
    assert_eq!(one.next(&[15]), Some(15));
    assert_eq!(one.next(&[15, 17]), Some(15));
}

#[test]
fn with_every_spare_key_lent_the_one_pressed_longest_ago_is_lent_anew() {
    let mut lends = Lends::holding(vec![(17, LAMBDA), (15, AIN)]);
    assert_eq!(lends.next(&[]), Some(17));
    assert_eq!(lends.next(&[15, 17]), Some(17));
    // A press of the first makes the other the one pressed longest ago.
    lends.touch(17);
    assert_eq!(lends.next(&[]), Some(15));
    // A press of a key that is not lent changes nothing.
    lends.touch(8);
    assert_eq!(lends.next(&[]), Some(15));
    // Lent anew, a key lists its new keysym only and was pressed last.
    assert_eq!(lends.with(15, E_ACUTE), [(17, LAMBDA), (15, E_ACUTE)]);
    assert_eq!(lends.with(17, E_ACUTE), [(15, AIN), (17, E_ACUTE)]);
}

#[test]
fn a_key_that_was_given_back_is_lent_again_only_after_every_other_spare_key() {
    // 17 was lent and given back, and the layout lists it as spare again.
    let mut lends = Lends::holding(vec![(17, NO_SYMBOL)]);
    assert!(!lends.any(), "nothing is lent now");
    assert_eq!(lends.next(&[15, 17]), Some(15));
    assert_eq!(lends.next(&[17]), Some(17));
    // It is kept while it lists nothing, and forgotten once it lists
    // something: that is another program's doing.
    let spare = |names: [u32; 2]| Layout {
        first: 17,
        per: 2,
        names: names.to_vec(),
    };
    lends.keep(&spare([NO_SYMBOL; 2]));
    assert_eq!(lends.next(&[15, 17]), Some(15));
    lends.keep(&spare([0x61, 0x41]));
    assert_eq!(lends.next(&[15, 17]), Some(17));
}

#[test]
fn a_lent_key_that_another_program_changed_is_forgotten() {
    // Keys 8 to 11 of four keysyms: 8 and 9 as lent, the server listing
    // the one group of 9 twice, 10 given a letter since and 11 emptied.
    let keys = [
        lent(4, LAMBDA),
        vec![AIN; 4],
        vec![0x61, 0x41, NO_SYMBOL, NO_SYMBOL],
        vec![NO_SYMBOL; 4],
    ];
    let layout = Layout {
        first: 8,
        per: 4,
        names: keys.concat(),
    };
    let all = vec![(8, LAMBDA), (9, AIN), (10, E_ACUTE), (11, E_ACUTE)];
    let mut lends = Lends::holding(all);
    lends.keep(&layout);
    assert_eq!(lends.with(8, LAMBDA), [(9, AIN), (8, LAMBDA)]);
    // A key outside the layout is no key of it.
    let mut outside = Lends::holding(vec![(12, LAMBDA)]);
    outside.keep(&layout);
    assert!(!outside.any());
}
