//! The look that comes before every post: which keys count as a modifier
//! held, and that nothing is posted while one reads as held. Nothing here
//! shares the input of any thread.

use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};

use super::plain::{held, settled};

/// A key state with each of `down` held and each of `on` a lock turned on.
fn keys(down: &[usize], on: &[usize]) -> [u8; 256] {
    let mut keys = [0u8; 256];
    for key in down {
        keys[*key] |= 0x80;
    }
    for key in on {
        keys[*key] |= 1;
    }
    keys
}

#[test]
fn either_side_of_ctrl_alt_shift_and_win_is_a_modifier_held() {
    // Shift, Ctrl, Alt, then each side of them, then both Win keys.
    for key in [
        0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C,
    ] {
        assert!(held(&keys(&[key], &[])), "{key:#x}");
    }
    assert!(!held(&keys(&[], &[])));
    // A letter, Enter and a mouse button held are no modifier, and neither
    // is a lock that is on, nor Ctrl's own lock bit.
    assert!(!held(&keys(&[0x41, 0x0D, 0x01], &[0x14, 0x90, 0x91, 0x11])));
}

#[test]
fn the_first_look_only_gives_the_thread_the_keyboards_state() {
    // It read a modifier that was stale: the second look is the one asked.
    let mut looks = vec![false, true];
    let ran = settled(|| Ok(looks.pop().expect("two looks")), Duration::ZERO);
    assert_eq!(ran, Ok(()));
    assert!(looks.is_empty());
    // And a first look that read none is not taken for an answer.
    let mut looks = 0;
    let ran = settled(
        || {
            looks += 1;
            Ok(looks < 2)
        },
        Duration::ZERO,
    );
    assert_eq!((ran, looks), (Ok(()), 2));
}

#[test]
fn a_modifier_the_person_lets_go_is_waited_for() {
    let mut looks = 0;
    let ran = settled(
        || {
            looks += 1;
            Ok(looks < 4)
        },
        Duration::from_secs(60),
    );
    assert_eq!((ran, looks), (Ok(()), 4));
}

#[test]
fn a_modifier_that_stays_held_refuses_the_post() {
    for wait in [Duration::ZERO, Duration::from_millis(30)] {
        let refused = settled(|| Ok(true), wait).expect_err("it never reads as up");
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("modifier key"), "{refused}");
        assert!(refused.message.contains("Nothing was posted"), "{refused}");
    }
}

#[test]
fn a_look_that_fails_ends_the_wait_with_its_own_error() {
    let gone = || Error::new(ErrorCode::Refused, "could not read");
    assert_eq!(
        settled(|| Err(gone()), Duration::from_secs(60)),
        Err(gone())
    );
    let mut looks = 0;
    let second = settled(
        || {
            looks += 1;
            if looks == 2 { Err(gone()) } else { Ok(true) }
        },
        Duration::from_secs(60),
    );
    assert_eq!((second, looks), (Err(gone()), 2));
}
