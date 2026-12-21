//! A reply runs only lines the grammar takes, and all of those it means or
//! none.

use super::reply::{BLOCKS, MARK_INSIDE, NOTE_ALONE, Reply, UNCLOSED, parse};
use crate::actions::{Command, parse_batch};

fn lines(text: &str) -> Result<Reply, String> {
    Ok(Reply::Lines(batch(text), Vec::new()))
}

fn batch(text: &str) -> Vec<Command> {
    parse_batch(text, 100).unwrap()
}

fn read(reply: &str) -> Result<Reply, String> {
    parse(reply, 50)
}

#[test]
fn command_lines_alone_are_the_reply() {
    assert_eq!(read("click #2"), lines("click #2"));
    let reply = "set #4 \"sam\"\n\n  key tab*2  \r\nwait 100\n";
    assert_eq!(read(reply), lines("set #4 \"sam\"\nkey tab*2\nwait 100"));
}

#[test]
fn a_sentence_before_the_lines_is_talk() {
    let reply = "I will fill in the name first.\nThen I save.\n\nset #4 \"sam\"\nclick #2";
    assert_eq!(read(reply), lines("set #4 \"sam\"\nclick #2"));
}

#[test]
fn a_fence_holds_the_lines_and_the_rest_is_talk() {
    for reply in [
        "```\nclick #2\nwait 5\n```",
        "Here is what I do:\n```text\nclick #2\nwait 5\n```\nThat should save it.",
        // Lines outside a fence are talk too, also ones the grammar takes.
        "click #9\n```\nclick #2\nwait 5\n```\nclick #9",
        // A fence of more marks than three, and one with a word after.
        "````\nclick #2\nwait 5\n````",
    ] {
        assert_eq!(read(reply), lines("click #2\nwait 5"), "{reply}");
    }
}

#[test]
fn a_reply_with_no_command_line_runs_nothing() {
    for reply in [
        "",
        "  \n\n",
        "I am not sure what to do here.",
        "Click the Save button.",
        "```\n```",
        "1. click #2",
        "- click #2",
        "`click #2`",
    ] {
        assert_eq!(read(reply), Err("it holds no command line".to_owned()));
    }
}

#[test]
fn a_line_the_grammar_does_not_take_stops_the_whole_reply() {
    // After the first line that is meant, every line is meant.
    let said = read("click #2\nthen press the big button\nclick #3").unwrap_err();
    assert_eq!(
        said,
        "`then press the big button` is no command line: unknown command `then`"
    );
    let said = read("click #2\nclick 3").unwrap_err();
    assert!(said.starts_with("`click 3` is no command line: "), "{said}");
    // Inside a fence every line is meant, the first too.
    let said = read("```\nclik #2\nclick #3\n```").unwrap_err();
    assert_eq!(said, "`clik #2` is no command line: unknown command `clik`");
    let said = read("```\nclick #2\n# then the next\n```").unwrap_err();
    assert!(said.starts_with("`# then the next` is no command line"));
}

#[test]
fn what_is_told_back_of_a_line_is_short_and_stays_on_its_line() {
    let long = format!("click #2\nnope \u{1b}[2J{}", "x".repeat(200));
    let said = read(&long).unwrap_err();
    assert!(said.starts_with("`nope \\u{1b}[2J"), "{said}");
    assert!(said.contains('…') && !said.contains('\u{1b}'), "{said}");
}

#[test]
fn done_and_fail_end_the_task_and_stand_alone() {
    let done = Ok(Reply::Done("the draft is saved".to_owned()));
    assert_eq!(read("done \"the draft is saved\""), done);
    assert_eq!(
        read("It is saved now.\n```\ndone \"the draft is saved\"\n```"),
        done
    );
    let fail = Ok(Reply::Fail("no Save button \"here\"".to_owned()));
    assert_eq!(read(r#"fail "no Save button \"here\"""#), fail);

    for reply in [
        "click #2\ndone \"saved\"",
        "done \"saved\"\nclick #2",
        "done \"saved\"\nfail \"or not\"",
    ] {
        let said = read(reply).unwrap_err();
        assert!(said.starts_with("`done` and `fail` stand alone"), "{said}");
    }
}

#[test]
fn done_needs_its_words_and_nothing_else() {
    let done = "is not taken: `done` is written `done \"what was done\"`: the word, then what \
                was done in quotes, not empty, and nothing after it";
    let fail = "is not taken: `fail` is written `fail \"why\"`: the word, then why in quotes, \
                not empty, and nothing after it";
    for (reply, form) in [
        ("done", done),
        ("done saved", done),
        ("done \"a\" \"b\"", done),
        ("done \"\"", done),
        ("done \"   \"", done),
        ("done \"\u{200b}\"", done),
        ("  done\"\"", done),
        ("done \"unclosed", done),
        ("fail", fail),
        ("fail \"\"", fail),
        ("fail why", fail),
        ("I am finished.\ndone", done),
        ("```\nfail \"\"\n```", fail),
    ] {
        let said = read(reply).unwrap_err();
        assert!(said.ends_with(form), "{reply}: {said}");
        let line = reply.lines().last().map(str::trim).unwrap_or_default();
        assert!(
            said.starts_with(&format!("`{line}` ")) || line == "```",
            "{said}"
        );
    }
    // A word that only starts like one is no end of a task.
    for reply in ["Done \"a\"", "donee \"a\"", "failed \"a\""] {
        let said = read(reply);
        assert_eq!(said, Err("it holds no command line".to_owned()), "{reply}");
    }
}

#[test]
fn a_reply_holds_no_more_lines_than_a_batch() {
    assert!(parse("wait 1\nwait 2", 2).is_ok());
    let said = parse("wait 1\nwait 2\nwait 3", 2).unwrap_err();
    assert_eq!(said, "it holds more than 2 lines");
}

#[test]
fn more_than_one_fenced_block_runs_nothing() {
    for reply in [
        // An example, then the lines meant: both would press a button.
        "For example:\n```\nclick #3\n```\nSo I do:\n```\nclick #2\n```",
        "```\nclick #2\n```\n```\nwait 5\n```",
        "```\nclick #2\n```\n```\n```",
    ] {
        assert_eq!(read(reply), Err(BLOCKS.to_owned()), "{reply}");
    }
}

#[test]
fn a_fence_that_is_not_closed_runs_nothing() {
    for reply in [
        "```\nclick #2",
        "Here:\n```sh\nclick #2\nwait 5",
        "```\nclick #2\n```\n```\nwait 5",
        "click #2\n```",
    ] {
        assert_eq!(read(reply), Err(UNCLOSED.to_owned()), "{reply}");
    }
}

#[test]
fn a_fence_mark_anywhere_but_at_the_start_of_its_line_runs_nothing() {
    for reply in [
        "  ```\nclick #2\n  ```",
        "```\nclick #2\n ```",
        "Press it: ```click #2```",
        "```click #2```",
        "```\nclick #2 ```\n```",
        "click #2\ntype \"```\"",
    ] {
        assert_eq!(read(reply), Err(MARK_INSIDE.to_owned()), "{reply}");
    }
}

/// The lines of `text` to run, and `notes` beside them.
fn noted(text: &str, notes: &[&str]) -> Result<Reply, String> {
    let notes = notes.iter().map(|&note| note.to_owned()).collect();
    Ok(Reply::Lines(batch(text), notes))
}

#[test]
fn a_note_beside_command_lines_is_kept_and_is_no_line_to_run() {
    // Before the lines, between them and after them, with or without a
    // fence, and with a quote and a line break in its words.
    assert_eq!(
        read("note \"v 1.2\"\nclick #2"),
        noted("click #2", &["v 1.2"])
    );
    let reply = "I read it.\n```\nclick #2\nnote \"a \\\"b\\\"\\nc\"\nwait 5\n  note \"d\"\n```";
    assert_eq!(read(reply), noted("click #2\nwait 5", &["a \"b\"\nc", "d"]));
    // Its words are read for no meaning: none of these is a line to run.
    let reply = "note \"click #3\"\nnote \"done \\\"all\\\"\"\nwait 1";
    assert_eq!(read(reply), noted("wait 1", &["click #3", "done \"all\""]));
    // A note counts among the lines one reply may hold.
    assert!(parse("note \"a\"\nwait 1", 2).is_ok());
    let said = parse("note \"a\"\nnote \"b\"\nwait 1", 2).unwrap_err();
    assert_eq!(said, "it holds more than 2 lines");
}

#[test]
fn a_note_stands_beside_command_lines_and_nothing_else() {
    for reply in [
        "note \"a\"",
        "```\nnote \"a\"\nnote \"b\"\n```",
        "Talk.\nnote \"a\"",
    ] {
        assert_eq!(read(reply), Err(NOTE_ALONE.to_owned()), "{reply}");
    }
    for reply in ["note \"a\"\ndone \"read\"", "fail \"no\"\nnote \"a\""] {
        let said = read(reply).unwrap_err();
        assert!(said.starts_with("`done` and `fail` stand alone"), "{said}");
    }
}

#[test]
fn a_note_needs_its_words_and_nothing_else() {
    let form = "is not taken: `note` is written `note \"what to remember\"`: the word, then \
                your words in quotes, not empty, and nothing after it";
    for note in [
        "note",
        "note v 1.2",
        "note \"\"",
        "note \"\u{200b} \"",
        "note \"a\" \"b\"",
    ] {
        // Among the lines that are meant, it runs none of the reply.
        for reply in [
            format!("click #2\n{note}"),
            format!("```\n{note}\nclick #2\n```"),
        ] {
            let said = read(&reply).unwrap_err();
            assert!(said.ends_with(form), "{reply}: {said}");
        }
        // Before them it is talk, as a sentence that starts with the word
        // is, and as it was before a reply could hold a note.
        assert_eq!(
            read(&format!("{note}\nclick #2")),
            lines("click #2"),
            "{note}"
        );
    }
    let talk = "note that the dialog is open\nclick #2";
    assert_eq!(read(talk), lines("click #2"));
    // A word that only starts like it is no note.
    assert_eq!(read("Note \"a\"\nnotes \"b\"\nclick #2"), lines("click #2"));
}
