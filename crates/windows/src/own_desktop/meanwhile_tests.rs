//! Which new window is told of: one on the person's desktop alone.

use super::meanwhile::{Came, Made, Windows, came};

fn windows(here: &[Made], there: &[Made]) -> Windows {
    Windows {
        here: here.to_vec(),
        there: there.to_vec(),
    }
}

#[test]
fn a_window_is_told_of_when_the_persons_desktop_alone_has_a_new_one() {
    let was = windows(&[(1, 10)], &[(2, 20), (3, 30)]);
    for (now, expected) in [
        (windows(&[(1, 10)], &[(2, 20), (3, 30)]), Came::Nowhere),
        (windows(&[(1, 10)], &[(4, 40), (2, 20)]), Came::There),
        // Those that closed say nothing.
        (windows(&[], &[(3, 30)]), Came::Nowhere),
        // Windows gave the handle of a closed one to another program's.
        (windows(&[(1, 10)], &[(2, 21)]), Came::There),
        // The app's own dialog, whatever the person opens meanwhile.
        (windows(&[(1, 10), (5, 10)], &[(4, 40)]), Came::Here),
    ] {
        assert_eq!(came(&was, &now), expected, "{now:?}");
    }
}
