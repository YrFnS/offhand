//! How a text is laid out on a keyboard's layout and the group of it that
//! is active, which modifiers stop it, what an error says was typed, and
//! the guard that lets a held key go.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use offhand_core::error::{Error, ErrorCode};

use crate::keysym::{self, NO_SYMBOL, NUM_LOCK, RETURN, SHIFT_L, TAB};
use crate::person::Kind;
use crate::typing::{Layout, Stroke, Typing, Undo, group, in_the_way, num_lock, stroke};

/// A layout of two keysyms a key, from the code 8 up, as a US keyboard
/// lists some of its keys, with two spare keys and an old Greek one.
fn layout() -> Layout {
    let keys: [[u32; 2]; 12] = [
        [0x61, 0x41],          // 8: a A
        [0x31, 0x21],          // 9: 1 !
        [0xe9, NO_SYMBOL],     // 10: é, É with Shift
        [SHIFT_L, NO_SYMBOL],  // 11
        [RETURN, NO_SYMBOL],   // 12
        [TAB, 0xfe20],         // 13: Tab, ISO Left Tab
        [0x20, NO_SYMBOL],     // 14: space
        [NO_SYMBOL; 2],        // 15: spare
        [NUM_LOCK, NO_SYMBOL], // 16
        [NO_SYMBOL; 2],        // 17: spare, the last
        [0x7eb, 0x7cb],        // 18: λ Λ, as a Greek layout names them
        [0x41, 0x61],          // 19: A a, upper case first
    ];
    Layout {
        first: 8,
        per: 2,
        names: keys.concat(),
    }
}

fn of(c: char) -> Stroke {
    stroke(&layout(), 0, keysym::of(c).expect("a keysym"))
}

/// Keys of four keysyms, as the server lists a keyboard of two layouts:
/// the two of the first group, then the two of the second.
fn two_groups() -> Layout {
    let keys: [[u32; 4]; 7] = [
        [0x61, 0x41, 0x5d4, 0x5f0],               // 8: a A, Arabic sheen
        [0x31, 0x21, 0x31, 0x21],                 // 9: 1 ! in both
        [0x71, 0x51, 0x5d6, 0x5ee],               // 10: q Q, Arabic dad
        [SHIFT_L, NO_SYMBOL, SHIFT_L, NO_SYMBOL], // 11
        [0x62, 0x42, 0x0100_0644, 0x0100_0625],   // 12: b B, lam by its code
        [NO_SYMBOL; 4],                           // 13: spare
        [0x20, NO_SYMBOL, NO_SYMBOL, NO_SYMBOL],  // 14: space, listed once
    ];
    Layout {
        first: 8,
        per: 4,
        names: keys.concat(),
    }
}

const fn key(code: u8, shift: bool) -> Stroke {
    Stroke::Key { code, shift }
}

#[test]
fn ascii_is_typed_on_its_own_key_and_shift_only_where_the_key_needs_it() {
    assert_eq!(of('a'), key(8, false));
    assert_eq!(
        of('A'),
        key(19, false),
        "a key that gives it alone comes first"
    );
    assert_eq!(of('1'), key(9, false));
    assert_eq!(of('!'), key(9, true));
    assert_eq!(of(' '), key(14, false));
    assert_eq!(of('\n'), key(12, false));
    assert_eq!(of('\t'), key(13, false));
}

#[test]
fn latin1_on_the_layout_uses_its_key_and_its_upper_case_with_shift() {
    assert_eq!(of('é'), key(10, false));
    assert_eq!(of('É'), key(10, true), "a key that lists é alone");
}

#[test]
fn a_character_no_key_gives_is_lent_the_spare_key_by_its_keysym() {
    assert_eq!(of('ü'), Stroke::Lent { keysym: 0xfc });
    // λ by its Unicode keysym: the old Greek keysym is not read back.
    assert_eq!(
        of('λ'),
        Stroke::Lent {
            keysym: 0x0100_03bb
        }
    );
    assert_eq!(
        of('ع'),
        Stroke::Lent {
            keysym: 0x0100_0639
        }
    );
    assert_eq!(
        of('😀'),
        Stroke::Lent {
            keysym: 0x0101_f600
        }
    );
    assert_eq!(of('?'), Stroke::Lent { keysym: 0x3f });
}

#[test]
fn the_active_group_is_bits_13_and_14_of_the_mask_and_no_modifier() {
    assert_eq!(group(0), 0);
    assert_eq!(group(0x2000), 1);
    assert_eq!(group(0x4000), 2);
    assert_eq!(group(0x6000), 3);
    // Modifiers, buttons and the top bit beside it are not part of it.
    assert_eq!(group(0x2000 | 0x9fff), 1);
    assert_eq!(group(0x9fff), 0);
    assert!(in_the_way(0x6000, None, true).is_empty());
}

#[test]
fn a_character_is_typed_on_the_key_that_gives_it_in_the_active_group() {
    let layout = two_groups();
    let on = |group: usize, c: char| stroke(&layout, group, keysym::of(c).expect("a keysym"));
    assert_eq!(on(0, 'a'), key(8, false));
    assert_eq!(on(0, 'Q'), key(10, true));
    // In the second group those keys give Arabic letters, so no key
    // gives the Latin ones: the spare key does.
    assert_eq!(on(1, 'a'), Stroke::Lent { keysym: 0x61 });
    assert_eq!(on(1, 'Q'), Stroke::Lent { keysym: 0x51 });
    // A key that gives the same in both groups, and one of one group.
    assert_eq!((on(0, '1'), on(1, '1')), (key(9, false), key(9, false)));
    assert_eq!((on(0, '!'), on(1, '!')), (key(9, true), key(9, true)));
    assert_eq!((on(0, ' '), on(1, ' ')), (key(14, false), key(14, false)));
    // A letter of the second group is typed on its key there, and lent
    // in the first.
    assert_eq!(on(1, 'ل'), key(12, false));
    assert_eq!(on(1, 'إ'), key(12, true));
    assert_eq!(
        on(0, 'ل'),
        Stroke::Lent {
            keysym: 0x0100_0644
        }
    );
    assert_eq!(on(0, 'b'), key(12, false));
    assert_eq!(on(1, 'b'), Stroke::Lent { keysym: 0x62 });
    // An old Arabic keysym is not read back, in its own group either.
    assert_eq!(
        on(1, 'ش'),
        Stroke::Lent {
            keysym: 0x0100_0634
        }
    );
    assert_eq!(layout.key_for(SHIFT_L, 1), Some((11, false)));
}

#[test]
fn a_text_is_laid_out_in_the_first_two_groups_and_unsupported_in_the_others() {
    let layout = two_groups();
    // `a` on the spare key, `1` alone and `!` with Shift.
    let second = Typing::lay_out(&layout, 1, "a1!", false).expect("typed");
    assert_eq!(second.posts(), (Kind::Key, 4));
    let first = Typing::lay_out(&layout, 0, "aQ", false).expect("typed");
    assert_eq!(first.posts(), (Kind::Key, 3));
    for group in [2, 3] {
        let refused = Typing::lay_out(&layout, group, "a", false).expect_err("no such group");
        assert_eq!(refused.code, ErrorCode::Unsupported);
        let named = format!("layout {} of its layouts", group + 1);
        assert!(refused.message.contains(&named), "{}", refused.message);
        assert!(
            refused.message.contains("did not type `a`"),
            "{}",
            refused.message
        );
    }
}

#[test]
fn the_spare_keys_are_those_that_list_nothing() {
    let layout = layout();
    assert_eq!(layout.spares(), [15, 17]);
    assert_eq!(layout.of(16), Some(&[NUM_LOCK, NO_SYMBOL][..]));
    assert_eq!(layout.of(7), None);
    assert_eq!(layout.of(20), None);
    let full = Layout {
        first: 8,
        per: 1,
        names: vec![0x61, 0x62],
    };
    assert!(full.spares().is_empty());
    let none = Layout {
        first: 8,
        per: 0,
        names: Vec::new(),
    };
    assert_eq!((none.spares(), none.key_for(0x61, 0)), (Vec::new(), None));
}

fn refused(layout: &Layout, text: &str) -> Error {
    Typing::lay_out(layout, 0, text, false).expect_err("cannot be typed")
}

/// `layout` with a letter on each of its two spare keys.
fn no_spare() -> Layout {
    let mut no_spare = layout();
    no_spare.names[14..16].copy_from_slice(&[0x62, NO_SYMBOL]);
    no_spare.names[18..20].copy_from_slice(&[0x63, NO_SYMBOL]);
    assert!(no_spare.spares().is_empty());
    no_spare
}

#[test]
fn a_text_counts_one_press_for_each_character_and_one_for_each_shift() {
    let typed = Typing::lay_out(&layout(), 0, "a!é λ\n", false).expect("typed");
    assert_eq!(typed.posts(), (Kind::Key, 7));
    let plain = Typing::lay_out(&layout(), 0, "a1", false).expect("typed");
    assert_eq!(plain.posts(), (Kind::Key, 2));
}

#[test]
fn a_text_that_needs_a_key_the_layout_lacks_is_unsupported_whole() {
    let no_spare = no_spare();
    assert_eq!(refused(&no_spare, "aλ").code, ErrorCode::Unsupported);
    Typing::lay_out(&no_spare, 0, "a!", false).expect("no spare key needed");
    // A key that is lent already can be lent anew.
    Typing::lay_out(&no_spare, 0, "aλ", true).expect("a lent key is lent anew");

    let mut no_shift = layout();
    no_shift.names[6] = NO_SYMBOL;
    let lacks = refused(&no_shift, "a!");
    assert_eq!(lacks.code, ErrorCode::Unsupported);
    assert!(
        lacks.message.contains("no Shift key for the character `!`"),
        "{}",
        lacks.message
    );
    Typing::lay_out(&no_shift, 0, "aλ", false).expect("no Shift needed");
}

#[test]
fn a_line_that_fails_at_its_third_character_names_it_and_says_the_two_before_were_typed() {
    // Core sends a line one character to an event, so each is laid out
    // by itself: `a` and `b` are typed before `λ` is found to have no key.
    let no_spare = no_spare();
    let mut line = "abλcd".chars().map(|c| c.to_string());
    let mut next = || Typing::lay_out(&no_spare, 0, &line.next().expect("a character"), false);
    assert_eq!(next().expect("a is typed").posts(), (Kind::Key, 1));
    assert_eq!(next().expect("b is typed").posts(), (Kind::Key, 1));
    let third = next().expect_err("no key gives it and none is spare");
    assert_eq!(third.code, ErrorCode::Unsupported);
    for said in [
        "no key that gives it and no spare key to lend it to for the character `λ`",
        "offhand did not type `λ`",
        "what the line has before that was typed, and nothing after it",
    ] {
        assert!(third.message.contains(said), "{}", third.message);
    }
    assert!(
        !third.message.contains("nothing was typed"),
        "{}",
        third.message
    );
}

#[test]
fn a_control_character_is_refused_with_what_was_typed_before_it() {
    let escape = refused(&layout(), "\u{1b}");
    assert_eq!(escape.code, ErrorCode::Unsupported);
    for said in [
        "a type line cannot send the control character",
        "press its key with a key line",
        "offhand did not type `",
        "what the line has before that was typed, and nothing after it",
    ] {
        assert!(escape.message.contains(said), "{}", escape.message);
    }
}

#[test]
fn a_modifier_held_or_locked_is_in_the_way_but_num_lock() {
    let (shift, lock, control, mod2, mod5) = (1, 1 << 1, 1 << 2, 1 << 4, 1 << 7);
    assert!(in_the_way(0, None, true).is_empty());
    assert_eq!(in_the_way(shift, None, false), ["Shift"]);
    assert_eq!(in_the_way(control | mod5, None, false), ["Control", "Mod5"]);
    // Num Lock, here Mod2, changes only the number pad.
    assert!(in_the_way(mod2, Some(4), true).is_empty());
    assert_eq!(in_the_way(mod2, None, true), ["Mod2"]);
    // Caps Lock changes a letter only.
    assert_eq!(in_the_way(lock, Some(4), true), ["Lock"]);
    assert!(in_the_way(lock, Some(4), false).is_empty());
}

#[test]
fn num_lock_is_the_modifier_with_a_key_that_lists_it() {
    // Two keys to a modifier: Shift has 11, Mod2 has 16, Num Lock.
    let mut modifiers = [0_u8; 16];
    modifiers[0] = 11;
    modifiers[9] = 16;
    assert_eq!(num_lock(&modifiers, 2, &layout()), Some(4));
    modifiers[9] = 0;
    assert_eq!(num_lock(&modifiers, 2, &layout()), None);
    assert_eq!(num_lock(&[], 0, &layout()), None);
}

/// A guard that counts its undoes.
fn counted(undone: &Cell<u32>) -> Undo<impl FnMut() -> Result<(), Error> + '_> {
    Undo::new(move || {
        undone.set(undone.get() + 1);
        Ok(())
    })
}

#[test]
fn the_guard_undoes_once_when_told_and_not_again_when_dropped() {
    let undone = Cell::new(0);
    counted(&undone).now().expect("undone");
    assert_eq!(undone.get(), 1);
}

#[test]
fn the_guard_undoes_when_dropped_on_an_error_or_a_panic() {
    let undone = Cell::new(0);
    let failed = || -> Result<(), Error> {
        let _lent = counted(&undone);
        Err(Error::new(ErrorCode::Io, "the press failed"))
    };
    assert!(failed().is_err());
    assert_eq!(undone.get(), 1, "on the error");

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let _lent = counted(&undone);
        panic!("a bug between the lend and the give-back");
    }));
    assert!(panicked.is_err());
    assert_eq!(undone.get(), 2, "on the panic");
}

#[test]
fn the_guards_error_is_seen_through_now() {
    let failing = Undo::new(|| Err(Error::new(ErrorCode::Io, "the server went away")));
    assert_eq!(failing.now().expect_err("failed").code, ErrorCode::Io);
}
