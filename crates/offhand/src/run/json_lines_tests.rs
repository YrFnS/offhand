//! `offhand run --json-lines`: each step is one line of JSON, printed when
//! what became of it is known, and the lines are a contract.

use super::typed::Typed;
use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::Error;
use offhand_core::platform::Platform;
use serde_json::Value;

use super::config_tests::Temporary;
use super::run_watched;
use crate::args::{Cli, RunArgs, parse};
use crate::envelope::ending;
use crate::test_desktop::{desktop, golden};

/// An output that keeps each text as it was flushed.
#[derive(Default, Clone)]
struct Flushed(Rc<RefCell<(Vec<u8>, Vec<String>)>>);

impl Write for Flushed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut held = self.0.borrow_mut();
        let text = String::from_utf8(std::mem::take(&mut held.0)).expect("UTF-8");
        held.1.push(text);
        Ok(())
    }
}

/// The arguments of a run with the replies of `script` and `options`, and
/// the files that hold them.
fn arguments(name: &str, script: &str, options: &[&str]) -> (RunArgs, [Temporary; 2]) {
    let config = Temporary::new(&format!("lines-{name}.toml"), "");
    let script = Temporary::new(&format!("lines-{name}.txt"), script);
    let paths = [config.path(), script.path()];
    let fixed = ["run", "open Ana's\nmessage", "--json-lines", "--config"];
    let line = fixed
        .into_iter()
        .chain([paths[0].as_str(), "--script", &paths[1]]);
    let Ok(Cli::Run(args)) = parse(line.chain(options.iter().copied()).map(str::to_owned)) else {
        panic!("the arguments of run parse: {options:?}");
    };
    (args, [config, script])
}

/// What was printed as the run went, a text for each flush, and the last
/// line.
fn run(name: &str, script: &str, shown: Option<Shown>) -> (Vec<String>, String, bool) {
    let (args, _files) = arguments(name, script, &[]);
    let mut out = Flushed::default();
    let make = |_: &Config, _: Desktop| -> Result<(Box<dyn Platform>, Option<Shown>), Error> {
        Ok((Box::new(desktop()), shown))
    };
    let (result, done) = run_watched(&args, Some(&mut out), &Typed::nothing(), make);
    assert!(result.is_ok(), "the run starts");
    let printed = out.0.borrow().1.clone();
    // The last line, as `report_line` prints it.
    let (_, last, _) = ending("run", result, done);
    (printed, format!("{last}\n"), done)
}

#[test]
fn each_step_is_one_line_as_the_golden_file_says() {
    let script = "I open the message.\nclick #7\n---\nnope\n---\ndone \"the message is open\"\n";
    let (printed, end, done) = run("golden", script, None);
    assert!(done);
    // One flush for the start and one for each step, each a whole line.
    assert_eq!(printed.len(), 4);
    assert!(printed.iter().all(|line| line.matches('\n').count() == 1));
    let all = printed.concat() + &end;
    assert_eq!(all, golden("run_json_lines.jsonl"));
}

#[test]
fn a_step_holds_what_the_one_result_of_json_holds_of_it() {
    let script = "click #7\n---\nfail \"no\\nway\"\n";
    let (printed, end, done) = run("same", script, None);
    assert!(!done);
    let (mut args, _files) = arguments("whole", script, &[]);
    (args.json_lines, args.json) = (false, true);
    let make = |_: &Config, _: Desktop| -> Result<(Box<dyn Platform>, Option<Shown>), Error> {
        Ok((Box::new(desktop()), None))
    };
    let (_, whole) = run_watched(&args, None, &Typed::nothing(), make)
        .0
        .expect("the run starts");
    for (index, step) in whole["steps"].as_array().unwrap().iter().enumerate() {
        let line: Value = serde_json::from_str(&printed[index + 1]).expect("a line of JSON");
        let mut data = line["data"].clone();
        assert_eq!(data["step"], index + 1);
        let data = data.as_object_mut().unwrap();
        data.remove("step");
        data.remove("event");
        assert_eq!(Some(&*data), step.as_object());
    }
    let end: Value = serde_json::from_str(&end).unwrap();
    // The task was not done, so the command ends with 1 and the last line
    // is not `ok`; each line before it is, for it only says what happened.
    assert_eq!(end["ok"], false);
    let said_ok = |line: &String| line.contains(r#""ok":true"#);
    assert!(printed.iter().all(said_ok), "{printed:?}");
    assert_eq!(end["data"]["state"], whole["end"]["state"]);
    assert_eq!(end["data"]["message"], whole["end"]["message"]);
}

#[test]
fn the_last_line_says_that_the_person_did_not_see_the_agents_desktop() {
    let (_, end, _) = run("unseen", "fail \"no\"", Some(Shown::Lost));
    let end: Value = serde_json::from_str(&end).unwrap();
    assert!(end["data"]["watch"].is_string(), "{end}");
}
