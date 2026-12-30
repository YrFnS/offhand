//! The reader takes every record the writer writes, with its numbers, and
//! every word the writer can write; it refuses every line that is not a
//! record.

use offhand_core::brain::{End, ModelError, Step, Timing, Tokens, Took};

use super::read::{CODES, COMMANDS, Kind, Record, STATES, code, parse};
use super::{command_name, state};
use crate::step_log_tests::{RUN, lines, written};

#[test]
fn every_record_written_reads_back_with_its_numbers() {
    let records: Vec<Record> = written().lines().map(|line| parse(line).unwrap()).collect();
    assert_eq!(records.len(), 7);
    assert!(records.iter().all(|record| record.run == RUN));
    let Kind::Step(step) = &records[2].kind else {
        panic!("the third record is a step: {:?}", records[2]);
    };
    let (times, commands) = (step.times, &step.commands);
    let (stopped, screen) = (&step.stopped, &step.screen);
    assert_eq!(commands, &["set", "click", "wait"]);
    assert_eq!((*stopped, *screen), (Some("refused"), Some("changed")));
    assert_eq!((times.observe, times.inference), (1200, 3400));
    assert_eq!((times.transport, times.dispatch), (None, Some(800)));
    assert_eq!(times.response, Some(150_000));
}

#[test]
fn every_command_end_and_code_is_one_of_the_words_the_reader_takes() {
    let examples = [
        "click #1",
        "move #1",
        "drag #1 #2",
        "scroll #1 down",
        "type \"a\"",
        "set #1 \"a\"",
        "key tab",
        "focus #1",
        "toggle #1",
        "check #1",
        "uncheck #1",
        "expand #1",
        "collapse #1",
        "select #1",
        "window front",
        "open \"a\"",
        "wait 1",
        "confirm \"a\"",
    ];
    let names: Vec<&str> = lines(&examples).iter().map(command_name).collect();
    assert_eq!(names, COMMANDS);
    let ends = [
        End::Done(String::new()),
        End::Failed(String::new()),
        End::Steps,
        End::Time,
        End::NoProgress,
        End::NoCommand,
        End::NeedsConfirm(String::new()),
        End::Stopped,
        End::Paused,
        End::Model(ModelError::Final(String::new())),
    ];
    let states: Vec<&str> = ends.iter().map(state).collect();
    assert_eq!(states, STATES);
    assert_eq!(
        state(&End::Model(ModelError::Transient(String::new()))),
        "model"
    );
    let codes: Vec<&str> = CODES.iter().map(|each| code(*each)).collect();
    let unique: std::collections::BTreeSet<&&str> = codes.iter().collect();
    assert_eq!(unique.len(), CODES.len());
}

#[test]
fn a_line_that_is_not_a_record_is_refused_with_its_reason() {
    let step = written().lines().nth(1).unwrap().to_owned();
    let changed = |from: &str, to: &str| {
        assert!(step.contains(from), "{from}");
        step.replacen(from, to, 1)
    };
    for (line, why) in [
        ("not json".to_owned(), "it is not JSON"),
        ("[1, 2]".to_owned(), "it is not a JSON object"),
        (
            changed("\"record\":\"step\"", "\"record\":\"stop\""),
            "`record` is not",
        ),
        (
            changed("\"run\":\"1766", "\"run\":\"a\\n1766"),
            "`run` is not a mark",
        ),
        (
            changed("\"took\":\"nothing\"", "\"took\":\"x\""),
            "`took` is not one",
        ),
        (
            changed("\"observe_us\":1200", "\"observe_us\":-1"),
            "`observe_us` is not",
        ),
        (
            changed("\"observe_us\":1200", "\"observe_us\":null"),
            "`observe_us` is not",
        ),
        (
            changed("\"check\":null", "\"check\":1"),
            "`check` is neither",
        ),
        (
            changed("\"commands\":[]", "\"commands\":[\"tap\"]"),
            "`commands` holds",
        ),
        (
            changed("\"commands\":[]", "\"commands\":\"click\""),
            "`commands` is not a list",
        ),
        (changed("\"ran\":null,", ""), "`ran` is missing"),
        (
            changed("\"ran\":null", "\"ran\":null,\"said\":\"x\""),
            "it holds a key no record has: `said`",
        ),
        (
            changed("\"stopped\":null", "\"stopped\":\"oops\""),
            "`stopped` is neither",
        ),
    ] {
        let error = parse(&line).expect_err(&line);
        assert!(error.starts_with(why), "{line}: {error}");
    }
    let start = written()
        .lines()
        .next()
        .unwrap()
        .replacen("\"format\":1", "\"format\":2", 1);
    assert!(parse(&start).unwrap_err().contains("format 2"));
    let start = written()
        .lines()
        .next()
        .unwrap()
        .replacen("\"own\"", "\"elsewhere\"", 1);
    assert!(parse(&start).unwrap_err().starts_with("`desktop` is not"));
}

#[test]
fn a_counted_step_is_written_with_its_tokens_and_reads_back_with_them() {
    let tokens = Tokens {
        input: 1200,
        output: 34,
    };
    let line = |tokens| {
        let timing = Timing {
            tokens,
            ..Timing::default()
        };
        let step = Step {
            said: String::new(),
            plain: false,
            took: Took::Fail(String::new()),
            pictured: false,
            timing,
        };
        super::step(RUN, 1, &step).to_string()
    };
    let read = |line: &str| -> Result<Option<Tokens>, String> {
        match parse(line)?.kind {
            Kind::Step(step) => Ok(step.tokens),
            kind @ (Kind::Start(_) | Kind::End(_)) => panic!("a step: {kind:?}"),
        }
    };
    let counted = line(Some(tokens));
    assert_eq!(read(&counted), Ok(Some(tokens)));
    // A step that was not counted has neither key, as one that was written
    // before a step had them.
    assert!(!line(None).contains("tokens"), "{}", line(None));
    assert_eq!(read(&line(None)), Ok(None));
    // Half a count, and what is no number of 0 or more, is no record.
    for (from, to, why) in [
        ("\"input_tokens\":1200,", "", "`input_tokens` is missing"),
        ("\"output_tokens\":34,", "", "`output_tokens` is missing"),
        (
            "\"input_tokens\":1200",
            "\"input_tokens\":\"1200\"",
            "`input_tokens` is not",
        ),
        (
            "\"output_tokens\":34",
            "\"output_tokens\":-34",
            "`output_tokens` is not",
        ),
        (
            "\"output_tokens\":34",
            "\"output_tokens\":null",
            "`output_tokens` is not",
        ),
    ] {
        assert!(counted.contains(from), "{from}");
        let error = read(&counted.replacen(from, to, 1)).expect_err(to);
        assert!(error.starts_with(why), "{to}: {error}");
    }
}
