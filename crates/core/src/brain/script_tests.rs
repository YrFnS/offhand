//! A script is cut into replies at its `---` lines and at nothing else.

use super::model::{Model, ModelError, Turn};
use super::script::Scripted;

/// Every reply the script gives, then the error it ends with.
fn replies(script: &str) -> (Vec<String>, ModelError) {
    let turn = Turn {
        instructions: "",
        task: "",
        earlier: "",
        answer: "",
        screen: "",
        picture: None,
    };
    let mut model = Scripted::from_text(script);
    let mut given = Vec::new();
    loop {
        match model.reply(&turn, &mut || false) {
            Ok(reply) => given.push(reply),
            Err(error) => return (given, error),
        }
    }
}

#[test]
fn a_line_of_three_dashes_ends_a_reply() {
    let script =
        "open \"Character Map\"\nwait 1500\n---\nNow Select.\nclick #5\n  ---  \ndone \"ok\"\n";
    let (given, _) = replies(script);
    assert_eq!(
        given,
        [
            "open \"Character Map\"\nwait 1500",
            "Now Select.\nclick #5",
            "done \"ok\""
        ]
    );
}

#[test]
fn a_reply_is_given_as_it_was_written() {
    // A fence, a line the grammar does not take and dashes inside a line
    // are the reply's own: the loop reads them as it reads a model's.
    let script = "```\nclick #2\n```\n---\nfly --- away\n----\n";
    let (given, _) = replies(script);
    assert_eq!(given, ["```\nclick #2\n```", "fly --- away\n----"]);
}

#[test]
fn an_empty_reply_is_a_reply_and_a_blank_end_is_none() {
    let (given, _) = replies("click #2\n---\n---\nwait 1\n---\n\n");
    assert_eq!(given, ["click #2", "", "wait 1"]);
    assert_eq!(replies("").0, [""; 0]);
    assert_eq!(replies("\n  \n").0, [""; 0]);
}

#[test]
fn line_ends_of_windows_and_a_byte_order_mark_are_not_part_of_a_reply() {
    let (given, _) = replies("\u{feff}click #2\r\n---\r\nwait 1\r\n");
    assert_eq!(given, ["click #2", "wait 1"]);
}

#[test]
fn a_script_that_ran_out_says_so_for_good() {
    let (_, error) = replies("click #2\n---\nwait 1");
    let said = "the script ran out: it held 2 replies, and the task was not ended by then";
    assert_eq!(error, ModelError::Final(said.to_owned()));
    let (_, error) = replies("click #2");
    let said = "the script ran out: it held 1 reply, and the task was not ended by then";
    assert_eq!(error, ModelError::Final(said.to_owned()));
}
