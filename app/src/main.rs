//! `offhand-panel`: a window that lists every agent working on this PC, with
//! a Stop for each and one for all, and starts a task of the person's own.
//! On Windows it stays behind an icon in the notification area when the
//! window is closed. All it knows and does goes through the `offhand` CLI.
// No console window beside the panel. Tests keep theirs.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod agents;
mod offhand;
mod panel;
mod run;
// The characters that hide or reorder text are listed once, in core. The
// file is taken alone, because core as a crate would bring its dependencies
// into this lock file.
#[allow(dead_code)]
#[path = "../../crates/core/src/text.rs"]
mod text;
mod ui {
    #![allow(clippy::todo, clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
    slint::include_modules!();
}

use std::process::ExitCode;

use offhand::Offhand;

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let named = match (arguments.next(), arguments.next(), arguments.next()) {
        (None, ..) => None,
        (Some(flag), Some(path), None) if flag == "--offhand" => Some(path.into()),
        _ => {
            eprintln!("usage: offhand-panel [--offhand <path of offhand>]");
            return ExitCode::from(2);
        }
    };
    match panel::run(Offhand::new(named)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("offhand-panel: {error}");
            ExitCode::FAILURE
        }
    }
}
