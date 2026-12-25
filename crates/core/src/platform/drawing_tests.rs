//! The frame lies around its element and never on it.

use super::frame;
use crate::perception::Bounds;

#[test]
fn a_frame_closes_around_the_element_and_covers_nothing_of_it() {
    let around = Bounds {
        x: 100,
        y: 50,
        width: 40,
        height: 20,
    };
    let parts = frame(around);
    let drawn = |x, y| parts.iter().filter(|part| part.holds(x, y)).count();
    for x in 90..150 {
        for y in 40..80 {
            let outer = (96..144).contains(&x) && (46..74).contains(&y);
            let wanted = usize::from(outer && !around.holds(x, y));
            assert_eq!(drawn(x, y), wanted, "{x},{y}");
        }
    }
}
