use std::sync::Arc;

use super::*;
use crate::offhand::tests::{self as fake, Fake};
use crate::ui::Trouble;

/// A task of a test, whose program is ended when the test is over, however
/// it ends: a fake that hangs would run on.
pub struct Over(pub Arc<Run>);

impl Drop for Over {
    fn drop(&mut self) {
        _ = self.0.program().kill();
    }
}

/// A task that does not end by itself, and the id of its process.
fn hanging(test: &str) -> (Fake, Over, u32) {
    let fake = Fake::new(test).says("run.hang", "");
    let run = Run::start(&fake.offhand(), "", "", "a task").unwrap();
    let process = run.process;
    (fake, Over(Arc::new(run)), process)
}

pub fn runs(run: &Over) -> bool {
    matches!(run.0.program().try_wait(), Ok(None))
}

/// The id of its process, which a list names it by.
pub fn process(run: &Over) -> u32 {
    run.0.process
}

#[test]
fn a_task_in_the_list_is_stopped_by_offhand_and_its_program_is_left_alone() {
    let (fake, run, process) = hanging("listed");
    let fake = fake
        .says("agents.out", &fake::list(&[fake::agent(2, process)]))
        .says("stop.out", r#"{"data":{"stopped":[2]}}"#);
    assert_eq!(run.0.halt(&fake.offhand()), Halt::Stopped);
    let stop = format!("stop 2 --id a{process} --json");
    assert!(fake.calls().contains(&stop));
    assert!(runs(&run) && !run.0.ended_here());
    // Nor when offhand does not stop it.
    let fake = fake.says("stop.out", r#"{"data":{"stopped":[]}}"#);
    assert_eq!(run.0.halt(&fake.offhand()), Halt::LeftRunning);
    assert!(runs(&run));
}

#[test]
fn a_task_that_is_not_in_the_list_is_ended_by_its_handle() {
    let (fake, run, _) = hanging("unlisted");
    // Another agent is in the list, with another process.
    let fake = fake.says("agents.out", &fake::list(&[fake::agent(2, 1)]));
    // One that left the list has not ended while its program runs.
    assert_eq!(run.0.left(), Halt::Gone);
    assert_eq!(run.0.halt(&fake.offhand()), Halt::Ended);
    assert!(run.0.ended_here());
    assert_ne!(run.0.end().code, "0");
    assert!(!fake.calls().iter().any(|call| call.starts_with("stop")));
    assert_eq!(run.0.halt(&fake.offhand()), Halt::Over);
    assert_eq!(run.0.left(), Halt::Over);
}

#[test]
fn a_task_is_not_ended_by_a_list_that_offhand_warns_of() {
    let (fake, run, process) = hanging("warned");
    // The list of another folder than the one the task may be in.
    let warned = |agents: &[String]| {
        let warning = r#"],"warning":"the config file has\u202e an error"}}"#;
        fake::list(agents).replace("]}}", warning)
    };
    let fake = fake.says("agents.out", &warned(&[fake::agent(2, 1)]));
    let unsure = Halt::Unsure("the config file has an error".into());
    assert_eq!(run.0.halt(&fake.offhand()), unsure);
    assert!(runs(&run) && !run.0.ended_here());
    // In a list with a warning it is still stopped by offhand.
    let fake = fake
        .says("agents.out", &warned(&[fake::agent(2, process)]))
        .says("stop.out", r#"{"data":{"stopped":[2]}}"#);
    assert_eq!(run.0.halt(&fake.offhand()), Halt::Stopped);
    assert!(runs(&run));
}

#[test]
fn a_task_is_not_ended_while_the_list_does_not_say_that_it_is_not_in_it() {
    let (fake, run, _) = hanging("unread");
    // No list at all.
    let Halt::Failed(failure) = run.0.halt(&fake.offhand()) else {
        panic!("a list that cannot be read");
    };
    assert_eq!(failure.trouble, Trouble::Silent);
    // An agent that says nothing of itself may be the task.
    let silent = r#"{"number":2,"id":"a20","process":null,"client":null,"desktop":null,"window":null,"state":null,"started":null}"#;
    let fake = fake.says("agents.out", &fake::list(&[silent.into()]));
    assert_eq!(run.0.halt(&fake.offhand()), Halt::Unread);
    assert!(runs(&run) && !run.0.ended_here());
}

#[test]
fn the_end_of_a_task_is_its_exit_code_and_what_offhand_said_last() {
    let fake = Fake::new("end")
        .says(
            "run.out",
            "step 1: click #3\nnot done: the model gave up\n\n",
        )
        .says("run.err", "offhand: warning: no timing log\n")
        .says("run.code", "1");
    let run = Run::start(&fake.offhand(), "", "", "a task").unwrap();
    let said = "not done: the model gave up offhand: warning: no timing log";
    let end = End {
        code: "1".into(),
        said: said.into(),
    };
    assert_eq!(run.end(), end);
    // Of more than there is room for, the end is kept: the last error.
    let long = format!("{}offhand: no window is named\n", "é warning\n".repeat(500));
    let fake = fake.says("run.err", &long);
    let run = Run::start(&fake.offhand(), "", "", "a task").unwrap();
    let said = run.end().said;
    assert!(said.starts_with('…') && said.ends_with("warning offhand: no window is named"));
    // The mark, and at most a space less.
    assert!((LONGEST_END..=LONGEST_END + 1).contains(&said.chars().count()));
}

#[test]
fn a_task_that_prints_much_is_never_held_up() {
    let fake = Fake::new("much").says("run.out", &"a line of a step\n".repeat(100_000));
    let run = Run::start(&fake.offhand(), "", "", "a task").unwrap();
    assert_eq!(run.end().said, "a line of a step");
}
