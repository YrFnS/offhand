//! The `offhand` command line.

mod act;
mod args;
mod config_file;

#[cfg(test)]
mod args_tests;

use std::process::ExitCode;

use offhand_core::error::Error;
use offhand_core::output;
use offhand_core::text::printable;
use serde_json::Value;

use crate::args::Cli;

const HELP: &str = "\
offhand: let an AI agent use your computer while you keep using it

Usage:
  offhand act [options] [LINE]...   Run command lines, one command per LINE
  offhand help                      Show this text
  offhand version                   Show the version

Options for act:
  --mode <dry-run|background|drive>  How to act (default: from the config, else dry-run)
  --stdin                            Read command lines from standard input
  --config <path>                    Use this config file
  --json                             Print one JSON object instead of text

Only dry-run works in this build: it shows what would happen and does nothing.
";

fn main() -> ExitCode {
    // Lossy, because `std::env::args` panics on an argument that is not Unicode.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    // Only `act` prints JSON, so only its argument errors use the envelope.
    let json = args.first().is_some_and(|command| command == "act")
        && args.iter().any(|arg| arg == "--json");
    let cli = match args::parse(args.into_iter()) {
        Ok(cli) => cli,
        Err(error) => {
            if json {
                println!("{:#}", output::failure("act", &error));
            } else {
                eprintln!(
                    "offhand: {}\nRun `offhand help` for usage.",
                    printable(&error.message)
                );
            }
            return ExitCode::from(2);
        }
    };
    match cli {
        Cli::Help => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Cli::Version => {
            println!("offhand {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Cli::Act(args) => {
            let result = act::run(&args, &mut std::io::stdin().lock());
            report(
                "act",
                args.json,
                result.map(|plan| (plan.to_text(), plan.to_json())),
            )
        }
    }
}

/// Prints a command's result as text or as the JSON envelope.
fn report(command: &str, json: bool, result: Result<(String, Value), Error>) -> ExitCode {
    match result {
        Ok((text, data)) => {
            if json {
                println!("{:#}", output::success(command, data));
            } else {
                print!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            if json {
                println!("{:#}", output::failure(command, &error));
            } else {
                eprintln!("offhand: {}", printable(&error.message));
            }
            ExitCode::FAILURE
        }
    }
}
