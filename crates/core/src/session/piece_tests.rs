//! A text read in pieces while its app goes on: what changed between two of
//! them is said, and what only grew is not.

use super::Session;
use super::fixtures::{MODES, fake, session_with, show, tree, tree_with};
use super::stop_key_tests::moments;
use crate::config::{Config, Limits};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Piece;
use crate::platform::RawElement;
use crate::platform::fake::FakePlatform;

/// #4, the field "To", holds `text`.
fn holding(text: &str) -> RawElement {
    tree_with("To", |to| to.value = Some(text.to_owned()))
}

/// A session that gives four characters at a time, has read the window with
/// `text` in #4, and has read the first piece of that.
fn begun(platform: &mut FakePlatform, text: &str) -> Session {
    show(platform, holding(text));
    let limits = Limits {
        text_piece_chars: 4,
        ..Limits::default()
    };
    let mut session = session_with(Mode::Background, limits);
    session.observe(platform).expect("the window reads");
    let first = session.text(platform, 4, 0).expect("the first piece");
    assert_eq!((first.more_from, first.changed), (Some(4), false));
    session
}

fn said(piece: Result<Piece, Error>) -> (String, bool) {
    let piece = piece.expect("a piece");
    (piece.text, piece.changed)
}

#[test]
fn a_text_that_changed_before_the_piece_says_so_and_one_that_grew_does_not() {
    let mut fake = fake();
    let mut session = begun(&mut fake, "one two six");
    // More at the end, and a change after what was read, are no loss.
    show(&mut fake, holding("one ten six and more"));
    let second = session.text(&mut fake, 4, 4);
    assert_eq!(said(second), ("ten ".to_owned(), false));

    // A line put in before it moves what comes next.
    show(&mut fake, holding("new one ten six and more"));
    let third = session.text(&mut fake, 4, 8).expect("a piece");
    assert!(third.changed);
    let form = third.to_text(80);
    assert!(
        form.ends_with(
            "from 8, more from 12:\nthe text before this piece changed since the last one: read \
             it again from 0\n\"ten \"\n"
        ),
        "{form}"
    );
    assert_eq!(third.to_json(80)["changed"], true);
    // From 0 on it is a text of its own, and what follows fits it.
    assert!(!said(session.text(&mut fake, 4, 0)).1);
    let next = session.text(&mut fake, 4, 4).expect("a piece");
    assert!(!next.changed && next.to_json(80).get("changed").is_none());
}

#[test]
fn a_piece_from_further_up_does_not_hide_a_change_below_it() {
    let mut fake = fake();
    let mut session = begun(&mut fake, "one two six ten");
    assert!(!said(session.text(&mut fake, 4, 4)).1);
    assert!(!said(session.text(&mut fake, 4, 8)).1);
    assert!(!said(session.text(&mut fake, 4, 1)).1);
    show(&mut fake, holding("one two 666 ten"));
    assert!(said(session.text(&mut fake, 4, 12)).1);
}

#[test]
fn a_text_that_became_shorter_than_the_place_says_that_it_changed() {
    let mut fake = fake();
    let mut session = begun(&mut fake, "one two six");
    show(&mut fake, holding("one"));
    let error = session.text(&mut fake, 4, 4).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    let said = "the text of #4 has only 3 characters: it changed since the last piece, so read \
                it again from 0";
    assert_eq!(error.message, said);
}

#[test]
fn a_number_that_is_another_element_now_gives_no_piece() {
    let mut fake = fake();
    let mut session = begun(&mut fake, "one two six");
    // Another snapshot, in which #4 is the button that was #5.
    let mut fewer = holding("one two six");
    fewer.children.remove(2);
    show(&mut fake, fewer);
    session.observe(&mut fake).expect("the window reads");
    let error = session.text(&mut fake, 4, 4).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(
        error.message.starts_with("#4 is another element"),
        "{error:?}"
    );
    // It can be read as what it is now.
    assert_eq!(said(session.text(&mut fake, 4, 0)).0, "Arch");

    // The same snapshot, and the element is gone or shows another row.
    let mut session = begun(&mut fake, "one two six");
    let mut gone = tree();
    gone.children.remove(2);
    show(&mut fake, gone);
    let error = session.text(&mut fake, 4, 4).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    let mut session = begun(&mut fake, "one two six");
    let other = tree_with("To", |to| {
        (to.name, to.value) = ("Cc".to_owned(), Some("one two six".to_owned()));
    });
    show(&mut fake, other);
    let error = session.text(&mut fake, 4, 4).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
}

#[test]
fn a_name_that_is_the_text_may_grow_and_a_label_may_not() {
    let long = "word ".repeat(100);
    let named = |name: &str| tree_with("3 unread", |text| text.name = name.to_owned());
    let limits = || Limits {
        text_piece_chars: 400,
        ..Limits::default()
    };
    let mut fake = fake();
    show(&mut fake, named(&long));
    let mut session = session_with(Mode::Background, limits());
    session.observe(&mut fake).expect("the window reads");
    assert_eq!(said(session.text(&mut fake, 7, 0)).0, long[..400]);
    show(&mut fake, named(&format!("{long}and on")));
    let rest = session.text(&mut fake, 7, 400);
    assert_eq!(said(rest), (format!("{}and on", &long[400..]), false));

    show(&mut fake, named("Row 4"));
    session.observe(&mut fake).expect("the window reads");
    show(&mut fake, named("Row 40"));
    let error = session.text(&mut fake, 7, 0).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
}

#[test]
fn a_number_means_nothing_before_the_window_was_read() {
    let mut session = session_with(Mode::Background, Limits::default());
    let error = session.text(&mut fake(), 4, 0).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
}

#[test]
fn a_field_that_became_a_password_and_one_inside_the_element_give_nothing() {
    for mode in MODES {
        let mut fake = fake();
        let mut session = session_with(mode, Limits::default());
        session.observe(&mut fake).expect("the window reads");
        // #1 is the window, which holds the password field #8.
        for id in [1, 8] {
            let error = session.text(&mut fake, id, 0).unwrap_err();
            assert_eq!(error.code, ErrorCode::Refused, "{mode:?} #{id}");
        }
        let hidden = tree_with("To", |to| {
            (to.value, to.state.password) = (Some("hunter2".to_owned()), true);
        });
        show(&mut fake, hidden);
        let error = session.text(&mut fake, 4, 0).unwrap_err();
        assert_eq!(error.code, ErrorCode::Refused, "{mode:?}");
        assert!(!error.message.contains("hunter2"));
    }
}

#[test]
fn a_piece_of_no_characters_is_refused_by_its_setting() {
    let error = Config::from_toml("[limits]\ntext_piece_chars = 0").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(error.message, "limits.text_piece_chars must be at least 1");
    assert!(Config::from_toml("[limits]\ntext_piece_chars = 1").is_ok());
}

#[test]
fn a_session_the_person_stopped_reads_no_text() {
    let mut fake = fake();
    let mut session = begun(&mut fake, "one two six");
    fake.press(&moments([0, 100]));
    let error = session.text(&mut fake, 4, 0).unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(error.message.contains("stop key"), "{error:?}");
}
