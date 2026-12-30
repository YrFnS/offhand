//! Which windows of a drawing show while a question does, and what one line
//! of a label holds. No server is asked: the windows are numbers here.

use std::time::{Duration, Instant};

use offhand_core::text::{is_invisible, is_unprintable};

use crate::drawn_rules::{Kept, Looked, line, noted};

fn latin(ch: char) -> bool {
    u32::from(ch) < 0x250
}

fn shown(line: &[u16]) -> String {
    line.iter()
        .filter_map(|unit| char::from_u32((*unit).into()))
        .collect()
}

/// One look that the server does all of.
fn look(kept: &mut Kept, asked: bool, now: Instant) -> Looked {
    let looked = kept.looks(asked, false, now);
    kept.did(&looked, asked);
    looked
}

fn hidden(ids: &[u32]) -> Looked {
    Looked {
        hidden: ids.to_vec(),
        ..Looked::default()
    }
}

fn back(ids: &[u32]) -> Looked {
    Looked {
        shown: ids.to_vec(),
        ..Looked::default()
    }
}

#[test]
fn nothing_two_platforms_drew_is_mapped_while_a_question_of_any_shows() {
    let start = Instant::now();
    let after = |millis: u64| start + Duration::from_millis(millis);
    let (mut one, mut other) = (Kept::default(), Kept::default());
    // Each has a text of the agent's, which goes by itself, and a frame.
    one.takes(vec![11, 12], 1, Some(after(30_000)), false);
    other.takes(vec![21, 22], 1, Some(after(2000)), false);
    assert_eq!(look(&mut one, false, after(100)), Looked::default());
    // The session of neither asks: each unmaps its own at its next look,
    assert_eq!(look(&mut one, true, after(200)), hidden(&[11, 12]));
    assert_eq!(look(&mut other, true, after(200)), hidden(&[21, 22]));
    // and at each look after it, as a picture maps what it put aside.
    assert_eq!(look(&mut one, true, after(300)), hidden(&[11, 12]));
    // What is drawn meanwhile is not mapped,
    one.takes(vec![13, 14], 1, Some(after(31_000)), true);
    assert_eq!(look(&mut one, true, after(1000)), hidden(&[13, 14]));
    // and what has its time over then goes all the same.
    let passed = Looked {
        gone: vec![21],
        hidden: vec![22],
        shown: Vec::new(),
    };
    assert_eq!(look(&mut other, true, after(2000)), passed);
    // After the question each maps what is left of its own, once.
    assert_eq!(look(&mut one, false, after(4000)), back(&[13, 14]));
    assert_eq!(look(&mut other, false, after(4000)), back(&[22]));
    assert_eq!(look(&mut other, false, after(4100)), Looked::default());
}

#[test]
fn what_one_look_could_not_do_the_next_one_asks_again() {
    let start = Instant::now();
    let after = |seconds: u64| start + Duration::from_secs(seconds);
    let mut kept = Kept::default();
    kept.takes(vec![1, 2, 3], 2, Some(after(2)), false);
    assert_eq!(kept.looks(false, false, after(1)), Looked::default());
    let first = kept.looks(false, false, after(2));
    assert_eq!(first.gone, [1, 2]);
    // The server did not answer: nothing is forgotten,
    assert_eq!(kept.looks(false, false, after(3)), first);
    // and nothing more that goes by itself is drawn until a look is done.
    kept.missed();
    assert!(kept.blind());
    kept.takes(vec![3], 0, None, false);
    assert!(kept.blind(), "a new drawing changes nothing of that");
    let next = kept.looks(false, false, after(4));
    assert_eq!(next, Looked::default());
    kept.did(&next, false);
    assert!(!kept.blind());
}

#[test]
fn what_a_question_unmapped_itself_is_mapped_at_the_first_look_with_no_question() {
    let now = Instant::now();
    let mut kept = Kept::default();
    kept.takes(vec![1, 2], 0, None, false);
    // Unmapped by a picture, which maps them again itself: they are left.
    assert_eq!(kept.looks(false, false, now), Looked::default());
    // Unmapped by a question that shows still: by this look too.
    assert_eq!(kept.looks(true, true, now), hidden(&[1, 2]));
    // By one that is gone, and that no look of this drawing saw: mapped,
    let after = kept.looks(false, true, now);
    assert_eq!(after, back(&[1, 2]));
    // at each look until the server has done it, and at none after.
    assert_eq!(kept.looks(false, true, now), after);
    kept.did(&after, false);
    assert_eq!(kept.looks(false, false, now), Looked::default());
}

#[test]
fn nothing_in_a_text_ends_its_line_reorders_it_or_hides_in_it() {
    let ends = [
        '\n', '\r', '\t', '\0', '\u{1b}', '\u{85}', '\u{2028}', '\u{2029}',
    ];
    let reorders = "\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\
                    \u{200e}\u{200f}\u{61c}";
    let hides = "\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}\u{ad}";
    for c in ends
        .into_iter()
        .chain(reorders.chars())
        .chain(hides.chars())
    {
        let text = format!("agent: Press{c}Save");
        let drawn = shown(&line(&text, &latin, &|_| 8));
        let escape = format!("agent: Press\\u{{{:x}}}Save", u32::from(c));
        assert_eq!(drawn, escape, "{c:?}");
        let unsafe_to_show = |c: char| is_unprintable(c) || is_invisible(c);
        assert!(!drawn.contains(unsafe_to_show), "{c:?}");
    }
    // What is written so already is drawn the same.
    let twice = shown(&line("agent: Press\\u{202e}Save", &latin, &|_| 8));
    assert_eq!(twice, "agent: Press\\u{202e}Save");
}

#[test]
fn the_root_names_every_question_that_is_open() {
    // The first question is alone there.
    assert_eq!(noted(&[], 7), [7]);
    // A second one leaves the first named: when the second closes, the first
    // is found there still, and no drawing is mapped beside it.
    assert_eq!(noted(&[(7, true)], 9), [7, 9]);
    // One that closed is named no longer, whichever it is,
    assert_eq!(noted(&[(7, true), (9, false)], 11), [7, 11]);
    assert_eq!(noted(&[(7, false), (9, true)], 11), [9, 11]);
    // and none is named twice by opening.
    assert_eq!(noted(&[(7, true)], 7), [7]);
    // Of more than are read, the newest stay.
    let many: Vec<_> = (1..=100).map(|id| (id, true)).collect();
    let kept = noted(&many, 101);
    assert_eq!((kept.len(), kept[0], kept[63]), (64, 38, 101));
}

#[test]
fn a_label_is_no_wider_than_1200_pixels() {
    // Eight pixels to a unit: 150 of them fit.
    let fits = "agent: ".to_owned() + &"x".repeat(143);
    assert_eq!(shown(&line(&fits, &latin, &|_| 8)), fits);
    // A longer one is cut where the line is full: in a word with no space
    // in it, which follows the mark and its space,
    let word = "agent: ".to_owned() + &"x".repeat(400);
    assert_eq!(shown(&line(&word, &latin, &|_| 8)), &word[..150]);
    // in a word after other words,
    let words = "agent: ".to_owned() + &"word ".repeat(47);
    assert_eq!(shown(&line(&words, &latin, &|_| 8)), &words[..150]);
    // and never in an escape, which is left out whole.
    let escape = "agent: ".to_owned() + &"x".repeat(140) + "\u{202e}x";
    assert_eq!(shown(&line(&escape, &latin, &|_| 8)), &escape[..147]);
}
