//! What a mark is named, and what is taken from one.

use std::process::Command;

use crate::mark::{alive, exited, name, process, said};
use crate::platform_tests::wait_for;

const AIN: u32 = 0x0100_0639;
const BACKSPACE: u32 = 0xff08;
const KP_DECIMAL: u32 = 0xffae;

#[test]
fn a_mark_is_named_for_its_process_and_no_other_name_is_a_mark() {
    assert_eq!(name(4711), "_OFFHAND_LENT_4711");
    assert_eq!(process(&name(4711)), Some(4711));
    assert_eq!(process(&name(u32::MAX)), Some(u32::MAX));
    for other in [
        "_OFFHAND_LENT",
        "_OFFHAND_LENT_",
        "_OFFHAND_LENT_+12",
        "_OFFHAND_LENT_12x",
        "_OFFHAND_LENT_99999999999",
        "X_OFFHAND_LENT_12",
        "_NET_ACTIVE_WINDOW",
    ] {
        assert_eq!(process(other), None, "{other}");
    }
}

#[test]
fn a_mark_says_the_keys_held_down_and_then_each_lent_key_with_its_keysym() {
    let keys = 8..=255;
    assert_eq!(said(&[], &keys), (vec![], vec![]));
    assert_eq!(said(&[50], &keys), (vec![50], vec![]));
    // No key is held down where the mark says 0.
    assert_eq!(said(&[0, 0, 248, AIN], &keys), (vec![], vec![(248, AIN)]));
    let both = said(&[50, 38, 248, AIN, 247, 0xe9], &keys);
    assert_eq!(both, (vec![50, 38], vec![(248, AIN), (247, 0xe9)]));
    // A last number without its pair says nothing.
    assert_eq!(said(&[0, 38, 248], &keys), (vec![38], vec![]));
}

#[test]
fn only_what_an_offhand_writes_is_taken_from_a_mark() {
    let keys = 8..=255;
    // A key gives Backspace, or a key of the number pad: no `type` line
    // lends those, so no mark has their key emptied.
    let forged = [0, 0, 22, BACKSPACE, 129, KP_DECIMAL, 248, AIN];
    assert_eq!(said(&forged, &keys), (vec![], vec![(248, AIN)]));
    // A number that is no key of the keyboard is no key.
    let outside = [7, 256, 7, AIN, 300, AIN, u32::MAX, AIN];
    assert_eq!(said(&outside, &keys), (vec![], vec![]));
    assert_eq!(said(&[8, 255, 8, AIN], &keys).0, [8, 255]);
    assert_eq!(said(&[8, 255, 8, AIN], &(9..=254)), (vec![], vec![]));
}

#[test]
fn a_process_that_has_exited_is_gone_before_its_parent_takes_its_exit() {
    assert!(exited("4711 (offhand) Z 1 4711 4711 0 -1 4227084 0"));
    assert!(exited("4711 (a) S (b c) X 1 4711"));
    // The state is what follows the name, whatever the name holds.
    assert!(!exited("4711 (Z) Z) S 1 4711"));
    assert!(!exited("4711 (offhand) R 1 4711"));
    assert!(!exited(""));

    assert!(alive(std::process::id()));
    // A child that has ended and whose exit nobody took yet.
    let mut child = Command::new("true").spawn().expect("true starts");
    let ended = wait_for(|| (!alive(child.id())).then_some(()));
    let folder = format!("/proc/{}", child.id());
    assert!(
        std::path::Path::new(&folder).exists(),
        "its exit is not taken"
    );
    child.wait().expect("true ends");
    ended.expect("a child that has ended is gone");
}
