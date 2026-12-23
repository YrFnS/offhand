//! What a pause leaves of an auto session, and how long the person's own
//! mouse and keyboard are watched.

use std::time::Duration;

use super::auto_person_tests::{REAL, REAL_INPUT_PAUSED, START, put, stopped};
use super::confirm_tests::Changing;
use super::fixtures::{batch, fake, fake_with, tree, tree_with};
use super::pause_tests::{grace, observed};
use crate::modes::Mode;
use crate::platform::{Answer, PersonWatch};

/// With the window in front, the person's keys go to whatever a line gives
/// the keyboard to. Behind it, only `focus` could give it to anything.
#[test]
fn a_pause_keeps_every_line_off_the_window_the_person_may_be_typing_in() {
    let offers_all = tree_with("Save draft", |save| {
        save.capabilities.toggle = true;
        save.capabilities.expand = true;
        save.capabilities.select = true;
    });
    let lines = [
        ("focus #4", false),
        ("click #2", true),
        ("set #4 \"Sam\"", true),
        ("scroll #6 down", true),
        ("toggle #2", true),
        ("expand #2", true),
        ("select #2", true),
    ];
    for (line, runs_behind) in lines {
        let mut fake = fake_with(offers_all.clone());
        let (mut session, number) = observed(Mode::Auto, &mut fake, &grace(0));
        fake.person().acts_after(1, Duration::ZERO);
        session.run(&mut fake, number, &batch(REAL)).unwrap();
        assert!(session.paused());
        let lines = batch(&format!("wait 5\n{line}"));
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(result.done, 1, "{line}");
        assert!(session.held_by_pause(stopped(&result)), "{line}");
        assert!(fake.received().is_empty(), "{line}");

        put(&mut fake, false, offers_all.clone());
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(result.stopped.is_none(), runs_behind, "{line}");
        assert_eq!(fake.received().is_empty(), !runs_behind, "{line}");
        assert!(session.paused());
    }
}

/// The person can bring it forward while a question about the line is open.
#[test]
fn a_pause_also_keeps_a_line_off_a_window_that_came_in_front_during_its_question() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Auto, &mut fake, &grace(0));
    fake.person().acts_after(1, Duration::ZERO);
    session.run(&mut fake, number, &batch(REAL)).unwrap();
    put(&mut fake, false, tree());
    fake.answer(Answer::Yes);
    let next = Some(tree());
    let mut screen = Changing { fake, next };
    let send = batch("click #3");
    let result = session.run(&mut screen, number, &send).unwrap();
    assert!(session.held_by_pause(stopped(&result)));
    assert_eq!(screen.fake.asked().len(), 1);
    assert!(screen.fake.received().is_empty());
}

#[test]
fn the_watch_starts_with_real_input_and_goes_on_while_a_line_acts_behind() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Auto, &mut fake, &grace(0));
    let lines = batch("click #2\nset #4 \"Sam\"");
    session.run(&mut fake, number, &lines).unwrap();
    assert!(!fake.person().asked().contains(&START));

    // It ends with the batch, and is no leave for a line behind to open a
    // list, which only a line of drive mode has.
    let before = fake.person().asked().len();
    let lines = format!("{REAL}\nwait 5\n{REAL}\nclick #2\nset #4 \"Sam\"\n{REAL}");
    let result = session.run(&mut fake, number, &batch(&lines)).unwrap();
    assert_eq!(result.stopped, None);
    assert_eq!(fake.person().asked()[before..], [START, PersonWatch::End]);
    assert!(fake.in_drive().is_empty());
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    let set = batch("set #4 \"Sam\"");
    session.run(&mut fake, number, &set).unwrap();
    assert_eq!(fake.in_drive().len(), 1);
}

#[test]
fn input_during_a_line_behind_pauses_the_real_input_after_it() {
    // One look finds no watch. Two before the click and one before each of
    // its three events see nothing. The next two are those before the line
    // behind and its act, and the one after them is the next line's.
    for (looks, done) in [(2 + 3, 1), (2 + 3 + 1, 1), (2 + 3 + 2, 2)] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Auto, &mut fake, &grace(0));
        fake.person().acts_after(looks, Duration::ZERO);
        let lines = batch(&format!("{REAL}\nclick #2\n{REAL}"));
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(result.done, done);
        assert!(stopped(&result).message.ends_with(REAL_INPUT_PAUSED));
        assert!(session.paused());
        assert_eq!(fake.person().asked(), [START, PersonWatch::End]);
    }
}
