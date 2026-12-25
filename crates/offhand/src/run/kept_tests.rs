//! A program that never rests is read no longer than its time, and no longer
//! than the person lets it.

use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::brain::{ModelError, STOP_LOOK};

use super::kept::{Asking, Kept};

/// A program that prints lines without end.
fn chatter() -> Kept {
    let command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/d", "/c", "for /l %i in (0,0,1) do @echo x"]);
        command
    } else {
        let mut command = Command::new("yes");
        command.arg("x");
        command
    };
    Kept::new(command).expect("it starts")
}

/// What is read of a program that has more lines ready, once `STOP_LOOK` and
/// more has passed.
fn next(wait: Duration, stopped: bool) -> ModelError {
    let program = chatter();
    let mut stops = || false;
    let first = program.line(&mut Asking::new(Duration::from_secs(20), &mut stops));
    first.expect("it prints");
    let mut stops = || stopped;
    let mut asking = Asking::new(wait, &mut stops);
    sleep(STOP_LOOK * 2);
    program.line(&mut asking).expect_err("a line was ready")
}

#[test]
fn its_time_ends_it_while_lines_are_ready() {
    let error = next(STOP_LOOK, false);
    assert!(matches!(error, ModelError::Transient(_)), "{error:?}");
}

#[test]
fn the_person_ends_it_while_lines_are_ready() {
    let error = next(Duration::from_secs(60), true);
    assert!(matches!(error, ModelError::Final(_)), "{error:?}");
}
