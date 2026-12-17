//! The command grammar is a contract. Every line of `golden/grammar.txt` is
//! `input => canonical form` or `input => error: message`; changing the file
//! is a breaking change.

use offhand_core::actions::{parse_batch, parse_line};
use offhand_core::error::ErrorCode;

const GOLDEN: &str = include_str!("golden/grammar.txt");

fn render(input: &str) -> String {
    match parse_line(input) {
        Ok(command) => command.to_string(),
        Err(error) => format!("error: {}", error.message),
    }
}

#[test]
fn every_golden_line_holds() {
    let mut checked = 0;
    for line in GOLDEN.lines().filter(|line| !line.is_empty()) {
        let (input, expected) = line
            .split_once(" => ")
            .expect("a golden line is `input => expected`");
        assert_eq!(render(input), expected, "input: {input}");
        checked += 1;
    }
    assert!(checked > 40, "the golden file lost its lines");
}

#[test]
fn canonical_forms_parse_back_to_themselves() {
    for line in GOLDEN.lines().filter(|line| !line.is_empty()) {
        let (_, expected) = line
            .split_once(" => ")
            .expect("a golden line is `input => expected`");
        if !expected.starts_with("error: ") {
            assert_eq!(render(expected), expected);
        }
    }
}

#[test]
fn a_batch_skips_blank_lines_and_names_the_failing_line() {
    let commands = parse_batch("click #1\n\n  \nwait 5\n", 10).expect("a valid batch");
    assert_eq!(commands.len(), 2);

    let error = parse_batch("click #1\n\nfly\n", 10).expect_err("line 3 is invalid");
    assert_eq!(error.code, ErrorCode::InvalidCommand);
    assert_eq!(error.message, "line 3: unknown command `fly`");
}

#[test]
fn a_batch_over_the_limit_is_refused() {
    assert!(parse_batch("wait 1\nwait 2", 2).is_ok());
    let error = parse_batch("wait 1\nwait 2\nwait 3", 2).expect_err("three is over two");
    assert_eq!(error.message, "the batch holds more than 2 commands");
}
