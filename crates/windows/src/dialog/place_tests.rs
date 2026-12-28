//! Where the parts of the question go.

use super::place::{laid, widest};

/// Lines 15 pixels high, as at a scale of 100 percent.
const LINE: i32 = 15;
const ROOM: (i32, i32) = (1920, 1040);

#[test]
fn the_buttons_are_under_the_text_beside_each_other_and_inside_the_window() {
    let text = (widest(LINE), 10 * LINE);
    let laid = laid(text, LINE, ROOM).expect("it fits");
    let [x, y, across, down] = laid.text;
    assert_eq!(
        (across, down),
        text,
        "the text has the room it was measured in"
    );
    let [yes_x, yes_y, yes_across, yes_down] = laid.yes;
    let [no_x, no_y, no_across, no_down] = laid.no;
    assert!(x > 0 && y > 0 && x + across < laid.size.0);
    assert!(yes_y > y + down, "under the text, with room between");
    assert_eq!((yes_y, yes_across, yes_down), (no_y, no_across, no_down));
    assert!(yes_x > 0 && yes_x + yes_across < no_x, "OK, then Cancel");
    assert!(no_x + no_across < laid.size.0 && no_y + no_down < laid.size.1);
}

#[test]
fn a_short_question_still_has_room_for_both_buttons() {
    let laid = laid((LINE, LINE), LINE, ROOM).expect("it fits");
    assert!(laid.yes[0] > 0, "{laid:?}");
    assert!(laid.no[0] + laid.no[2] < laid.size.0, "{laid:?}");
}

#[test]
fn a_question_that_does_not_fit_the_display_whole_is_not_laid_out() {
    let text = (widest(LINE), 40 * LINE);
    let fits = laid(text, LINE, ROOM).expect("it fits");
    let (across, down) = fits.size;
    assert!(laid(text, LINE, (across, down)).is_some(), "it just fits");
    assert_eq!(laid(text, LINE, (across - 1, down)), None, "too wide");
    assert_eq!(laid(text, LINE, (across, down - 1)), None, "too high");
}
