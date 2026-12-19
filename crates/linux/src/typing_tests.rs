//! How a text is laid out on a keyboard's layout, which modifiers stop
//! it, and the guard that undoes a lent key and a held one.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use offhand_core::error::{Error, ErrorCode};

use crate::keysym::{self, NO_SYMBOL, NUM_LOCK, RETURN, SHIFT_L, TAB};
use crate::person::Kind;
use crate::typing::{Layout, Stroke, Typing, Undo, in_the_way, num_lock, stroke};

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
    stroke(&layout(), keysym::of(c).expect("a keysym"))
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
fn the_spare_key_is_the_last_that_lists_nothing() {
    let layout = layout();
    assert_eq!(layout.spare(), Some(17));
    assert_eq!(layout.of(16), Some(&[NUM_LOCK, NO_SYMBOL][..]));
    assert_eq!(layout.of(7), None);
    assert_eq!(layout.of(20), None);
    let full = Layout {
        first: 8,
        per: 1,
        names: vec![0x61, 0x62],
    };
    assert_eq!(full.spare(), None);
    let none = Layout {
        first: 8,
        per: 0,
        names: Vec::new(),
    };
    assert_eq!((none.spare(), none.key_for(0x61)), (None, None));
}

fn keysyms(text: &str) -> Vec<u32> {
    text.chars()
        .map(|c| keysym::of(c).expect("a keysym"))
        .collect()
}

fn refused(layout: &Layout, text: &str) -> Error {
    Typing::lay_out(layout, &keysyms(text)).expect_err("cannot be typed")
}

#[test]
fn a_text_counts_one_press_for_each_character_and_one_for_each_shift() {
    let typed = Typing::lay_out(&layout(), &keysyms("a!é λ\n")).expect("typed");
    assert_eq!(typed.posts(), (Kind::Key, 7));
    let plain = Typing::lay_out(&layout(), &keysyms("a1")).expect("typed");
    assert_eq!(plain.posts(), (Kind::Key, 2));
}

#[test]
fn a_text_that_needs_a_key_the_layout_lacks_is_unsupported_whole() {
    let mut no_spare = layout();
    no_spare.names[14..16].copy_from_slice(&[0x62, NO_SYMBOL]);
    no_spare.names[18..20].copy_from_slice(&[0x63, NO_SYMBOL]);
    assert_eq!(no_spare.spare(), None);
    assert_eq!(refused(&no_spare, "aλ").code, ErrorCode::Unsupported);
    Typing::lay_out(&no_spare, &keysyms("a!")).expect("no spare key needed");

    let mut no_shift = layout();
    no_shift.names[6] = NO_SYMBOL;
    assert_eq!(refused(&no_shift, "a!").code, ErrorCode::Unsupported);
    Typing::lay_out(&no_shift, &keysyms("aλ")).expect("no Shift needed");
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
