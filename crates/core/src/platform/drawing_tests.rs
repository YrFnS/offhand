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

#[test]
fn what_goes_by_itself_is_left_for_the_rest_of_its_time_and_no_longer() {
    use std::time::Duration;

    use super::{Brief, Colour, Drawing, Form};

    let form = |colour| Form {
        colour,
        parts: Vec::new(),
    };
    let drawing = Drawing {
        forms: vec![form(Colour::Orange)],
        labels: Vec::new(),
        brief: Some(Brief {
            forms: vec![form(Colour::Red)],
            labels: Vec::new(),
            stays: Duration::from_secs(30),
        }),
    };
    // What stays is drawn last, over what goes by itself.
    let colours: Vec<Colour> = drawing.all_forms().map(|form| form.colour).collect();
    assert_eq!(colours, [Colour::Red, Colour::Orange]);
    let later = drawing.left(Duration::from_secs(10));
    let brief = later.brief.as_ref().expect("still there");
    assert_eq!(brief.stays, Duration::from_secs(20));
    for over in [30, 31] {
        let gone = drawing.left(Duration::from_secs(over));
        assert_eq!((gone.brief, gone.forms.len()), (None, 1), "{over}");
    }
    let only = Drawing {
        forms: Vec::new(),
        ..drawing
    };
    assert!(!only.is_empty() && only.left(Duration::from_secs(30)).is_empty());
}
