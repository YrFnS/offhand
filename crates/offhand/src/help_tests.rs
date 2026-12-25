//! `--help` after a command: its own part of the help, and all of it.

use crate::help::{HELP, of};

/// Every command the help lists, but the two that only print.
fn commands() -> Vec<&'static str> {
    let lines = HELP
        .lines()
        .filter_map(|line| line.strip_prefix("  offhand "));
    let named = lines.filter_map(|line| line.split_whitespace().next());
    let commands: Vec<&str> = named
        .filter(|name| !["help", "version"].contains(name))
        .collect();
    assert!(commands.len() >= 14, "{commands:?}");
    commands
}

/// The headings of the options in `text`.
fn headings(text: &str) -> Vec<&str> {
    let lines = text.lines();
    lines
        .filter(|line| line.starts_with("Options for"))
        .collect()
}

#[test]
fn a_command_shows_its_own_usage_and_options_and_no_others() {
    for command in commands() {
        let shown = of(command);
        let usages: Vec<&str> = shown
            .lines()
            .filter(|line| line.starts_with("  offhand "))
            .collect();
        assert_eq!(usages.len(), 1, "{command}: {usages:?}");
        assert!(usages[0].starts_with(&format!("  offhand {command} ")));
        let own = format!("Options for {command}:");
        let mut wanted = Vec::new();
        if !["replay", "skill"].contains(&command) {
            wanted.push("Options for every command:");
        }
        if headings(HELP).contains(&own.as_str()) {
            wanted.push(&own);
        }
        assert_eq!(headings(&shown), wanted, "{command}");
    }
    assert!(of("act").contains("--snapshot <mark>") && !of("act").contains("--script"));
    assert!(of("doctor").contains("doctor changes nothing"));
    assert!(of("stop").contains("force of the stop key"));
    for all in ["", "help", "--help", "-h", "fly"] {
        assert_eq!(of(all), HELP, "{all}");
    }
}

/// Every line of the help is in that of some command, so a paragraph that
/// is added under the options says whose it is.
#[test]
fn the_parts_make_up_the_whole() {
    let parts: Vec<String> = commands().into_iter().map(of).collect();
    let not_of_one = [
        "offhand: let an AI agent",
        "  offhand help ",
        "  offhand version ",
    ];
    for line in HELP.lines() {
        let in_one = parts.iter().any(|part| part.lines().any(|own| own == line));
        let passed = not_of_one.iter().any(|start| line.starts_with(start));
        assert!(in_one || passed, "{line}");
    }
}
