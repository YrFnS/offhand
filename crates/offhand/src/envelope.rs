//! Prints what a command found, as text or as the JSON envelope.

use std::process::ExitCode;

use offhand_core::error::Error;
use offhand_core::output;
use offhand_core::text::printable;
use serde_json::Value;

/// Prints a command's result as text or as the JSON envelope.
pub fn report(command: &str, json: bool, result: Result<(String, Value), Error>) -> ExitCode {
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
