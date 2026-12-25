//! Holds the skill file to the binary it ships in, so that what it teaches
//! cannot drift from what the parsers take. The file is read by these
//! conventions, which its author keeps:
//!
//! - a fenced block marked `act` holds command lines, one per line;
//! - a fenced block marked `sh` holds runs of the binary: every line that
//!   starts with `offhand`;
//! - an inline code span is on one line. One that starts with `offhand` is
//!   a run of the binary, one that starts with `--` an option with or
//!   without its value, one of lower-case words joined by `_` an error
//!   code, and one of several words a command line when its first word is
//!   a command of the grammar, or is a word that a `#`, a quote or a digit
//!   follows;
//! - under the heading `## Error codes`, each code heads one list item.

use std::collections::BTreeSet;

use offhand_core::actions::parse_line;
use offhand_core::error::ErrorCode;

use crate::args::{Cli, parse};
use crate::skill::SKILL;

/// The most lines and bytes the file may have: an agent reads it in one go.
const LINES: usize = 300;
const BYTES: usize = 16 * 1024;

/// Every stable error code. `listed` stops the build when core gains one.
const CODES: [ErrorCode; 10] = [
    ErrorCode::InvalidArgs,
    ErrorCode::InvalidCommand,
    ErrorCode::InvalidConfig,
    ErrorCode::Io,
    ErrorCode::NeedsConfirm,
    ErrorCode::NeedsDrive,
    ErrorCode::PermissionMissing,
    ErrorCode::Refused,
    ErrorCode::StaleRef,
    ErrorCode::Unsupported,
];

const fn listed(code: ErrorCode) -> bool {
    match code {
        ErrorCode::InvalidArgs
        | ErrorCode::InvalidCommand
        | ErrorCode::InvalidConfig
        | ErrorCode::Io
        | ErrorCode::NeedsConfirm
        | ErrorCode::NeedsDrive
        | ErrorCode::PermissionMissing
        | ErrorCode::Refused
        | ErrorCode::StaleRef
        | ErrorCode::Unsupported => true,
    }
}

/// One example of each is what the skill owes its reader.
const COMMANDS: [&str; 18] = [
    "check", "click", "collapse", "confirm", "drag", "expand", "focus", "key", "move", "open",
    "scroll", "select", "set", "toggle", "type", "uncheck", "wait", "window",
];

/// The lines of `text` inside the fenced blocks marked `mark`, or with no
/// mark the lines outside every fenced block.
fn lines_of(text: &'static str, mark: Option<&str>) -> Vec<&'static str> {
    let mut lines = Vec::new();
    // Inside a block: whether it is one that was asked for.
    let mut open = None;
    for line in text.lines() {
        match (line.strip_prefix("```"), open) {
            (Some(info), None) => open = Some(mark == Some(info)),
            (Some(_), Some(_)) => open = None,
            (None, Some(true)) => lines.push(line),
            (None, None) if mark.is_none() => lines.push(line),
            (None, Some(false) | None) => {}
        }
    }
    assert_eq!(open, None, "a fenced block is not closed");
    lines
}

/// The inline code spans of `text`, outside its fenced blocks.
fn spans_of(text: &'static str) -> Vec<&'static str> {
    let mut spans = Vec::new();
    for line in lines_of(text, None) {
        let parts: Vec<&str> = line.split('`').collect();
        assert_eq!(parts.len() % 2, 1, "a code span leaves its line: {line}");
        spans.extend(parts.into_iter().skip(1).step_by(2));
    }
    spans
}

/// The words of a command line as a shell parts them: at spaces, with
/// single and double quotes holding a word together.
fn words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    for letter in line.chars() {
        match (quote, letter) {
            (None, '\'' | '"') => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (Some(open), _) if open == letter => quote = None,
            (None, ' ') => words.extend(word.take()),
            (None | Some(_), _) => word.get_or_insert_default().push(letter),
        }
    }
    assert_eq!(quote, None, "an open quote in `{line}`");
    words.extend(word);
    words
}

/// What the argument parser makes of a run of the binary as it is shown.
fn run(shown: &str) -> Result<Cli, String> {
    let mut words = words(shown).into_iter();
    assert_eq!(words.next().as_deref(), Some("offhand"), "{shown}");
    parse(words).map_err(|error| error.message)
}

/// Whether `word` is a command of the grammar, as its parser says.
fn is_command(word: &str) -> bool {
    parse_line(word).map_or_else(
        |error| !error.message.starts_with("unknown command"),
        |_| true,
    )
}

/// The runs of the binary `text` shows: in its `sh` blocks and its spans.
fn runs_in(text: &'static str) -> Vec<&'static str> {
    let fenced = lines_of(text, Some("sh")).into_iter();
    let shown = fenced.chain(spans_of(text));
    shown.filter(|run| run.starts_with("offhand ")).collect()
}

/// The command lines `text` shows: in its `act` blocks, in its spans, and
/// as the arguments of the `offhand act` runs it shows.
fn command_lines_in(text: &'static str) -> Vec<String> {
    let fenced = lines_of(text, Some("act")).into_iter();
    let spans = spans_of(text).into_iter().filter(|span| {
        let (first, rest) = span.split_once(' ').unwrap_or((span, ""));
        // A made-up command is no command of the grammar, so a span is
        // also a command line by what follows its first word.
        let word = first.chars().all(|letter| letter.is_ascii_lowercase());
        let aimed = rest.starts_with(|next: char| matches!(next, '#' | '"' | '0'..='9'));
        !rest.is_empty() && (is_command(first) || word && aimed)
    });
    let mut lines: Vec<String> = fenced.chain(spans).map(str::to_owned).collect();
    for shown in runs_in(text) {
        if let Ok(Cli::Act(args) | Cli::ActOn(_, args) | Cli::ActNoWatch(_, args)) = run(shown) {
            lines.extend(args.lines);
        }
    }
    lines
}

/// The command lines of `text` that core's parser refuses, each with why.
fn bad_command_lines(text: &'static str) -> Vec<String> {
    let refused = |line: String| {
        let error = parse_line(&line).err()?;
        Some(format!("`{line}`: {}", error.message))
    };
    command_lines_in(text)
        .into_iter()
        .filter_map(refused)
        .collect()
}

/// The error codes that head the list items under `## Error codes`.
fn codes_listed(text: &'static str) -> BTreeSet<&'static str> {
    let (_, section) = text
        .split_once("\n## Error codes\n")
        .expect("the heading `## Error codes`");
    let section = section.split("\n## ").next().unwrap_or(section);
    let head = |line: &'static str| line.strip_prefix("- `")?.split_once("`:");
    section
        .lines()
        .filter_map(head)
        .map(|(code, _)| code)
        .collect()
}

/// The spans of `text` that are written as an error code is: lower-case
/// words joined by `_`.
fn codes_named(text: &'static str) -> BTreeSet<&'static str> {
    let written = |span: &&str| {
        span.contains('_')
            && span
                .chars()
                .all(|letter| letter == '_' || letter.is_ascii_lowercase())
    };
    spans_of(text).into_iter().filter(written).collect()
}

fn stable_codes() -> BTreeSet<&'static str> {
    assert!(CODES.into_iter().all(listed));
    CODES.into_iter().map(ErrorCode::as_str).collect()
}

/// The runs of the binary in `text` that the argument parser refuses. A
/// span of `offhand` and one word names a command and need not be a whole
/// run: `offhand act` takes lines.
fn bad_runs(text: &'static str) -> Vec<String> {
    let refused = |shown: &'static str| {
        let message = run(shown).err()?;
        let names = shown.split(' ').count() == 2 && !message.starts_with("unknown command");
        (!names).then(|| format!("`{shown}`: {message}"))
    };
    runs_in(text).into_iter().filter_map(refused).collect()
}

/// The option spans of `text` that no command takes: each is tried as it
/// is written, and one written without its value with a value, on the
/// three commands whose options the skill names.
fn bad_options(text: &'static str) -> Vec<&'static str> {
    let taken = |span: &&str| {
        let shown = words(span);
        let values: &[&[&str]] = match shown.len() {
            1 => &[&[], &["1"], &["drive"]],
            _ => &[&[]],
        };
        let begins: [&[&str]; 4] = [&["act", "wait 1"], &["act"], &["observe"], &["mcp"]];
        begins.iter().any(|begin| {
            values.iter().any(|value| {
                let begin = begin.iter().copied().map(str::to_owned);
                let value = value.iter().copied().map(str::to_owned);
                parse(begin.chain(shown.iter().cloned()).chain(value)).is_ok()
            })
        })
    };
    let options = spans_of(text)
        .into_iter()
        .filter(|span| span.starts_with("--"));
    options.filter(|span| !taken(span)).collect()
}

#[test]
fn every_command_line_shown_parses_and_every_command_is_shown() {
    assert_eq!(bad_command_lines(SKILL), Vec::<String>::new());
    let shown: BTreeSet<String> = command_lines_in(SKILL)
        .iter()
        .filter_map(|line| line.split(' ').next().map(str::to_owned))
        .collect();
    let owed: BTreeSet<String> = COMMANDS.into_iter().map(str::to_owned).collect();
    assert_eq!(shown, owed);
    assert!(COMMANDS.into_iter().all(is_command));
    // A made-up command is found, in a block, in a span and in a run.
    for wrong in [
        "```act\nclick #1\npress #2\n```\n",
        "Then `click #1 hard`.\n",
        "Then `tap #3` and `offhand windows`.\n",
        "```sh\noffhand act 'tap #3'\n```\n",
    ] {
        assert_eq!(bad_command_lines(wrong).len(), 1, "{wrong}");
    }
}

#[test]
fn the_error_codes_named_are_cores_and_every_one_is_listed() {
    assert_eq!(codes_listed(SKILL), stable_codes());
    let unknown: Vec<&str> = codes_named(SKILL)
        .difference(&stable_codes())
        .copied()
        .collect();
    assert_eq!(unknown, Vec::<&str>::new());
    // A code that is not core's is found where it is named.
    let wrong = "A line is `needs_focus`.\n\n## Error codes\n\n- `io`: it failed.\n";
    assert_eq!(codes_named(wrong), BTreeSet::from(["needs_focus"]));
    assert_eq!(codes_listed(wrong), BTreeSet::from(["io"]));
}

/// An `open` that failed may open its app late, and a second one then opens
/// it twice: the advice on `io` is to try again.
#[test]
fn the_advice_on_io_has_an_open_looked_for_before_it_is_tried_again() {
    let (_, codes) = SKILL.split_once("\n- `io`: ").expect("the item `io`");
    let item = codes.split("\n- `").next().unwrap_or(codes);
    let (_, open) = item.split_once("`open`").expect("the item names `open`");
    assert!(open.contains("look for its window"), "{item}");
}

#[test]
fn every_run_and_option_shown_is_one_the_argument_parser_takes() {
    assert_eq!(bad_runs(SKILL), Vec::<String>::new());
    assert_eq!(bad_options(SKILL), Vec::<&str>::new());
    assert!(runs_in(SKILL).len() >= 8, "the runs were not found");
    // A made-up command and a made-up option are found.
    let wrong = "```sh\noffhand watch\noffhand observe --all\n```\nRun `offhand act --fast`.\n";
    assert_eq!(bad_runs(wrong).len(), 3, "{:?}", bad_runs(wrong));
    assert_eq!(bad_options("Pass `--speed 2` or `--quick`.\n").len(), 2);
}

#[test]
fn the_file_is_a_skill_of_one_read() {
    let rest = SKILL.strip_prefix("---\n").expect("front matter first");
    let (front, body) = rest.split_once("\n---\n").expect("front matter ends");
    let field = |name: &str| {
        let line = front.lines().find_map(|line| line.strip_prefix(name));
        line.and_then(|rest| rest.strip_prefix(": "))
    };
    assert_eq!(field("name"), Some("offhand"));
    let description = field("description").expect("a description");
    assert!((1..=1024).contains(&description.chars().count()));
    // A colon and a space, or a space and a `#`, would end a plain YAML value.
    assert!(!description.contains(": ") && !description.contains(" #"));
    assert!(
        body.starts_with("\n# offhand\n"),
        "the body begins with its title"
    );
    assert!(SKILL.lines().count() <= LINES, "{}", SKILL.lines().count());
    assert!(SKILL.len() <= BYTES, "{} bytes", SKILL.len());
    // One line ending on every system, and the plain characters the
    // repository writes with.
    assert!(SKILL.is_ascii() && !SKILL.contains('\r') && SKILL.ends_with('\n'));
}

#[test]
fn skill_takes_no_option() {
    let cli = |args: &[&str]| parse(args.iter().map(|arg| (*arg).to_owned()));
    assert_eq!(cli(&["skill"]), Ok(Cli::Skill));
    assert_eq!(cli(&["skill", "--help"]), Ok(Cli::Help));
    assert_eq!(cli(&["skill", "-h"]), Ok(Cli::Help));
    for bad in ["--json", "--config", "--out", "extra"] {
        let error = cli(&["skill", bad]).expect_err(bad);
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{bad}");
    }
    assert_eq!(cli(&["skill"]).map(|cli| cli.place()), Ok((None, false)));
    assert!(crate::HELP.contains("  offhand skill  "));
}
