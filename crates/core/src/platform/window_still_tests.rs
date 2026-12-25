use std::time::{Duration, Instant};

use super::window_still::{Still, TOOK_NONE, TOOK_PART};
use super::{Placed, WindowState};
use crate::perception::Bounds;

const TICK: Duration = Duration::from_millis(1);

fn window(width: u32) -> Placed {
    Placed {
        state: WindowState::Normal,
        bounds: Bounds {
            x: 0,
            y: 0,
            width,
            height: 100,
        },
        front: false,
    }
}

#[test]
fn a_window_that_takes_nothing_is_given_longer_than_one_that_took_a_part() {
    let asked = Instant::now();
    let mut still = Still::new(window(300), asked);
    assert!(!still.stopped(window(300), asked + TOOK_PART));
    assert!(!still.stopped(window(300), asked + TOOK_NONE - TICK));
    assert!(still.stopped(window(300), asked + TOOK_NONE));

    let mut still = Still::new(window(300), asked);
    let took = asked + 3 * TICK;
    assert!(!still.stopped(window(310), took));
    assert!(!still.stopped(window(310), took + TOOK_PART - TICK));
    assert!(still.stopped(window(310), took + TOOK_PART));
}

#[test]
fn each_change_starts_the_wait_again_one_back_to_the_start_too() {
    let mut at = Instant::now();
    let mut still = Still::new(window(300), at);
    for width in [310, 320, 330, 300] {
        at += TOOK_PART - TICK;
        assert!(!still.stopped(window(width), at), "{width}");
    }
    assert!(!still.stopped(window(300), at + TOOK_PART - TICK));
    assert!(still.stopped(window(300), at + TOOK_PART));
}
