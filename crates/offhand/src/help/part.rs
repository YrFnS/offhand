//! The part of the help that is about one command.

use super::HELP;

/// The paragraphs under the options, by how each starts, and the commands
/// it is about.
const PARAGRAPHS: [(&str, &[&str]); 5] = [
    ("agents prints", &["agents", "stop"]),
    ("allow puts", &["allow"]),
    ("apps prints", &["apps", "displays"]),
    (
        "windows, apps,",
        &[
            "windows",
            "apps",
            "displays",
            "observe",
            "screenshot",
            "bench",
            "mcp",
            "run",
            "act",
        ],
    ),
    ("doctor changes", &["doctor"]),
];

/// What `offhand <command> --help` prints: the usage of `command`, its
/// options and what `HELP` says of it further down. All of `HELP` for a
/// word that is no command with a usage.
pub fn of(command: &str) -> String {
    let mut parts = HELP.trim_end().split("\n\n").skip(1);
    let usage = parts.next().unwrap_or_default();
    let named = format!("  offhand {command} ");
    let mut own = false;
    let usage: Vec<&str> = usage
        .lines()
        .filter(|line| {
            // A line that goes on with the one above stands further right.
            if line.starts_with("  offhand ") {
                own = line.starts_with(&named);
            }
            own
        })
        .collect();
    if matches!(command, "help" | "version") || usage.is_empty() {
        return HELP.to_owned();
    }
    let options = format!("Options for {command}:");
    let mut shown = format!("Usage:\n{}\n", usage.join("\n"));
    for part in parts {
        let about = if part.starts_with("Options for every command:") {
            // Their usage says which options they take.
            !matches!(command, "replay" | "skill")
        } else {
            part.starts_with(&options)
                || PARAGRAPHS
                    .iter()
                    .any(|(start, of)| part.starts_with(start) && of.contains(&command))
        };
        if about {
            shown = format!("{shown}\n{part}\n");
        }
    }
    shown + "\n`offhand help` prints the help of every command.\n"
}
