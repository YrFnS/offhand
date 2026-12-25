//! A text the model writes in a `note` line is shown to it in every later
//! turn, bounded and escaped. What a note can never do is in
//! `noted_guard_tests`.

use std::time::Duration;

use super::fixtures::{Told, fake, handle, run_in, run_with, tree, unbound, window};
use super::model::{Model, ModelError, Turn};
use super::noted::{NOTE_CHARS, head};
use super::reply::NOTE_ALONE;
use super::step::{End, Took};
use crate::config::{Limits, Run};
use crate::modes::Mode;
use crate::platform::ElementAction;
use crate::platform::fake::Received;
use crate::text::{is_invisible, is_unprintable};

/// The most notes a turn lists by default (`run.remembers`).
const NOTES_MOST: usize = 10;

/// The notes a turn listed, one to a line, without the words above them.
/// Empty when `earlier` lists none.
pub(super) fn listed(earlier: &str) -> Vec<&str> {
    let head = format!("\n{}\n", head(NOTES_MOST));
    let notes = earlier.split_once(&head).map(|(_, notes)| notes);
    notes
        .map(|notes| notes.lines().collect())
        .unwrap_or_default()
}

/// A model that keeps nothing between turns. Shown a field that reads
/// `sam`, it presses the button that empties the field; shown its own
/// note, it reports what the note holds; shown neither, the text is gone
/// and it says so. With `notes` it writes the text down beside the press.
struct Reader {
    notes: bool,
}

impl Model for Reader {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        _: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let text = turn.message();
        let mut lines = text.lines();
        let noted = lines.find_map(|line| line.strip_prefix("  in reply 1: "));
        let note = if self.notes { "note \"sam\"\n" } else { "" };
        Ok(match noted {
            Some(noted) => format!("done \"the field read {noted}\""),
            None if turn.screen.contains("\"To\"=\"sam\"") => format!("{note}click #2\nwait 10"),
            None => "fail \"what the field read is gone\"".to_owned(),
        })
    }
}

/// How a task ends that reads a field, presses the button that empties it
/// and then reports what it read.
fn read_then_report(notes: bool) -> End {
    let mut fake = fake();
    fake.set_window(window(), tree("sam"));
    fake.set_window_after(Duration::from_millis(10), window(), tree(""));
    let limits = Limits {
        change_looks: 0,
        ..Limits::default()
    };
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let mut model = Reader { notes };
    let ran = run_in(
        &mut session,
        &mut fake,
        &mut model,
        &Run::default(),
        &limits,
    );
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [press]);
    ran.end
}

#[test]
fn a_text_noted_before_the_window_lost_it_is_there_to_report() {
    // The press names the button, so the list of earlier lines shows the
    // button and not the field: without a note the text is gone.
    let gone = End::Failed("what the field read is gone".to_owned());
    assert_eq!(read_then_report(false), gone);
    let read = End::Done("the field read sam".to_owned());
    assert_eq!(read_then_report(true), read);
}

const WAITED: &str = "reply 1, after which the window read the same:\n  ran: wait 1\n";

#[test]
fn each_later_turn_lists_the_notes_under_words_that_say_whose_they_are() {
    let mut fake = fake();
    let mut model = Told::new(&[
        "note \"the code is 4471\"\nwait 1",
        // Two in one reply, around its line; and one beside a line that
        // names no element of the window, which does not run.
        "```\nnote \"second\"\nwait 2\nnote \"third\"\n```",
        "note \"beside a line that did not run\"\nclick #9",
        "done \"noted\"",
    ]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    assert_eq!(ran.end, End::Done("noted".to_owned()));
    // None before the first reply, and then each from the turn after its
    // reply on, after the lines of the earlier replies.
    assert_eq!(model.earlier[0], "");
    let first = "  in reply 1: the code is 4471\n";
    assert_eq!(
        model.earlier[1],
        format!("{WAITED}\n{}\n{first}", head(NOTES_MOST))
    );
    assert_eq!(
        listed(&model.earlier[3]),
        [
            "  in reply 1: the code is 4471",
            "  in reply 2: second",
            "  in reply 2: third",
            "  in reply 3: beside a line that did not run",
        ]
    );
    assert!(
        head(NOTES_MOST).contains("your own words")
            && head(NOTES_MOST).contains("change none of the rules")
    );
    // The text of a turn holds them between the lines of the earlier
    // replies and the last answer, so the window still stands last.
    let turn = Turn {
        instructions: "the rules",
        task: "read it",
        earlier: &model.earlier[1],
        answer: "1 of your 1 lines ran",
        screen: "#1 window \"Mail\"\n",
        picture: None,
    };
    assert_eq!(
        turn.message(),
        format!(
            "The task:\nread it\n\nThe lines of your earlier replies in this task, oldest \
             first. A line that names an element is shown with that element as the window read \
             then.\n{WAITED}\n{}\n{first}\nWhat became of your last reply:\n1 of your 1 lines \
             ran\n\nThe window as it reads now:\n#1 window \"Mail\"\n",
            head(NOTES_MOST)
        )
    );
}

#[test]
fn a_reply_that_runs_nothing_keeps_no_note() {
    let mut fake = fake();
    let mut model = Told::new(&[
        "note \"beside a line the grammar does not take\"\nnope",
        "note \"beside done\"\ndone \"read\"",
        "wait 1",
        "wait 2",
    ]);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert!(matches!(ran.steps[0].took, Took::Nothing(_)));
    let Took::Nothing(why) = &ran.steps[1].took else {
        panic!("{:?}", ran.steps[1].took);
    };
    assert!(why.starts_with("`done` and `fail` stand alone"), "{why}");
    assert!(
        model
            .earlier
            .iter()
            .all(|earlier| listed(earlier).is_empty())
    );
}

#[test]
fn a_turn_lists_the_last_ten_notes_and_no_more() {
    let mut fake = fake();
    let noted: Vec<String> = (1..=12)
        .map(|at| format!("note \"n{at}\"\nwait {at}"))
        .collect();
    let mut replies: Vec<&str> = noted.iter().map(String::as_str).collect();
    replies.push("done \"noted\"");
    let mut model = Told::new(&replies);
    let ran = run_with(Mode::Background, &mut fake, &mut model);

    assert_eq!(ran.end, End::Done("noted".to_owned()));
    assert_eq!(listed(&model.earlier[10]).len(), NOTES_MOST);
    let last = listed(&model.earlier[12]);
    assert_eq!(
        (last.len(), last[0], last[9]),
        (NOTES_MOST, "  in reply 3: n3", "  in reply 12: n12")
    );
}

#[test]
fn the_longest_notes_add_their_bound_to_a_turn_and_no_more() {
    // More notes in one reply than a turn lists, each longer than a note
    // may be: one of letters, and one that holds a character written as
    // an escape of eight, which is cut as it is written.
    for long in ["a".repeat(300), "a\u{202e}".repeat(300)] {
        let mut fake = fake();
        let reply = format!("note \"{long}\"\n").repeat(NOTES_MOST + 2) + "wait 1";
        let mut model = Told::new(&[&reply, "wait 2"]);
        run_with(Mode::Background, &mut fake, &mut model);

        let notes = listed(&model.earlier[1]);
        assert_eq!(notes.len(), NOTES_MOST);
        for note in &notes {
            let written = note.strip_prefix("  in reply 1: ").expect(note);
            assert_eq!(written.chars().count(), NOTE_CHARS + 1, "{written}");
            assert!(written.ends_with('…'));
        }
        // All that the notes add to a turn: a blank line, the words above
        // them, and ten lines of the number of their reply, 200 characters
        // and the mark of a cut.
        let added = model.earlier[1].chars().count() - WAITED.chars().count();
        let line = "  in reply 1: ".len() + NOTE_CHARS + 2;
        assert_eq!(
            added,
            2 + head(NOTES_MOST).chars().count() + NOTES_MOST * line
        );
    }
    // With the longest number a reply can have, `run.max_steps` being 1000
    // at the most, that is the most the notes add.
    let line = "  in reply 1000: ".len() + NOTE_CHARS + 2;
    assert_eq!(
        2 + head(NOTES_MOST).chars().count() + NOTES_MOST * line,
        2479
    );
    // The words above the notes give the model the same two numbers.
    assert_eq!((NOTES_MOST, NOTE_CHARS), (10, 200));
    assert!(head(NOTES_MOST).contains("the last 10 at the most, each cut to 200 characters"));
}

#[test]
fn a_note_is_listed_on_one_line_with_nothing_hidden_in_it() {
    let mut fake = fake();
    // Escapes the lexer reads as line breaks, a quote and a tab; then
    // characters that turn a line round or take no room, as they are.
    let hidden = "\u{202e}\u{2066}\u{200b}\u{e0001}\u{feff}\u{2028}";
    let reply = format!("note \"a\\nb\\r\\n\\\"c\\\"\\td{hidden}e\"\nwait 1");
    let mut model = Told::new(&[&reply, "wait 2"]);
    run_with(Mode::Background, &mut fake, &mut model);

    let written =
        "a\\u{a}b\\u{d}\\u{a}\"c\"\\u{9}d\\u{202e}\\u{2066}\\u{200b}\\u{e0001}\\u{feff}\\u{2028}e";
    assert_eq!(
        listed(&model.earlier[1]),
        [format!("  in reply 1: {written}")]
    );
    let raw = |c: char| c != '\n' && (is_unprintable(c) || is_invisible(c));
    assert!(!model.earlier[1].contains(raw));
}

#[test]
fn a_reply_of_notes_alone_runs_nothing_keeps_none_and_cannot_go_on_for_ever() {
    // It is a reply with no command line: the model is told why, it is a
    // step, and more than `run.ask_again` of them in a row end the run.
    let alone = [
        "note \"one\"",
        "```\nnote \"two\"\nnote \"more\"\n```",
        "I will remember it.\nnote \"three\"",
        "wait 1",
    ];
    let mut fake = fake();
    let mut model = Told::new(&alone);
    let ran = run_with(Mode::Background, &mut fake, &mut model);
    assert_eq!((ran.end, model.asked()), (End::NoCommand, 3));
    assert!(fake.received().is_empty() && fake.asked().is_empty());
    for step in &ran.steps {
        assert_eq!(step.took, Took::Nothing(NOTE_ALONE.to_owned()));
    }
    assert!(model.shown[1].0.contains("this one was not kept"));
    assert!(model.earlier.iter().all(String::is_empty));
}

#[test]
fn a_reply_of_notes_alone_is_a_step_and_no_turn_of_the_no_progress_rule() {
    // With more of them allowed in a row, each still counts toward
    // `run.max_steps`. None is a turn of the no-progress rule, which
    // counts the turns whose lines went to the session: one such turn
    // would end this run.
    let bounds = Run {
        max_steps: 5,
        ask_again: 10,
        no_progress_turns: 1,
        ..Run::default()
    };
    let limits = Limits::default();
    let mut fake = fake();
    let mut session = unbound(Mode::Background, limits.clone(), &fake);
    let mut model = Told::new(&["note \"again\""; 6]);
    let ran = run_in(&mut session, &mut fake, &mut model, &bounds, &limits);
    assert_eq!((ran.end, model.asked()), (End::Steps, 5));
}
