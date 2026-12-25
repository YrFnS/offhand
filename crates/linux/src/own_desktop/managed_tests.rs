//! The rules of the window manager that need no server.

use offhand_core::perception::Bounds;

use super::managed::{Fold, Places, asks_for_a_place, moved, raised, toggled};

const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn a_new_window_goes_a_step_beside_the_last_and_is_held_to_the_screen() {
    let places = Places {
        screen: (800, 600),
        of: None,
        asked: false,
        beside: 0,
    };
    assert_eq!(places.of(at(9, 9, 300, 200)), at(0, 0, 300, 200));
    let third = Places {
        beside: 2,
        ..places
    };
    assert_eq!(third.of(at(0, 0, 300, 200)), at(56, 56, 300, 200));
    assert_eq!(third.of(at(0, 0, 790, 900)), at(10, 0, 790, 600));
    let asked = Places {
        asked: true,
        ..third
    };
    assert_eq!(asked.of(at(100, 50, 300, 200)), at(100, 50, 300, 200));
    assert_eq!(asked.of(at(-20, 5000, 300, 200)), at(0, 400, 300, 200));
    let dialog = Places {
        of: Some(at(100, 100, 300, 200)),
        ..places
    };
    assert_eq!(dialog.of(at(0, 0, 100, 60)), at(200, 170, 100, 60));
}

#[test]
fn the_hints_say_who_chose_a_place() {
    assert!(asks_for_a_place(&[1]));
    assert!(asks_for_a_place(&[4 | 1 << 5]));
    assert!(!asks_for_a_place(&[1 << 5]));
    assert!(!asks_for_a_place(&[]));
}

#[test]
fn a_window_comes_forward_with_its_owners_below_and_its_dialogs_above() {
    // 2 is a dialog of 1, 3 one of 2, 5 one of 4; 6 and 7 go round.
    let of = |id| match id {
        2 => Some(1),
        3 => Some(2),
        5 => Some(4),
        6 => Some(7),
        7 => Some(6),
        _ => None,
    };
    let stack = [1, 2, 3, 4, 5];
    assert_eq!(raised(&stack, 1, of), [4, 5, 1, 2, 3]);
    assert_eq!(raised(&stack, 2, of), [4, 5, 1, 2, 3]);
    assert_eq!(raised(&stack, 3, of), [4, 5, 1, 2, 3]);
    assert_eq!(raised(&[2, 1, 4, 3], 3, of), [4, 1, 2, 3]);
    assert_eq!(raised(&[5, 4, 9], 4, of), [9, 4, 5]);
    assert_eq!(raised(&[6, 7, 9], 6, of), [9, 7, 6]);
}

#[test]
fn a_message_moves_only_what_its_flags_name() {
    let was = at(10, 20, 300, 200);
    let numbers = [(-5_i32).cast_unsigned(), 7, 400, 0];
    let ask = |flags| moved(was, [flags, numbers[0], numbers[1], numbers[2], numbers[3]]);
    assert_eq!(ask(1), was);
    assert_eq!(ask(1 << 8 | 1 << 9), at(-5, 7, 300, 200));
    assert_eq!(ask(1 << 10), at(10, 20, 400, 200));
    assert_eq!(ask(1 << 11).height, 1, "a window has a size");
}

#[test]
fn a_state_is_taken_away_added_or_changed() {
    let (none, full) = (Fold::None, Fold::Maximized);
    assert_eq!(toggled(none, full, 1), full);
    assert_eq!(toggled(full, full, 0), none);
    assert_eq!(toggled(Fold::Minimized, full, 0), Fold::Minimized);
    assert_eq!(toggled(none, full, 2), full);
    assert_eq!(toggled(full, full, 2), none);
}
