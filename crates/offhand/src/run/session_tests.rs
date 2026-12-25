//! One program of the harness for the whole run: that it answers every turn,
//! when another one takes its place, and that none outlives its run. The
//! program is this test program again, which stands in for a harness (see
//! `a_stand_in_for_a_harness_that_stays`), so no test asks a real one.

use std::ffi::OsStr;
use std::io::{self, BufRead as _, Write as _};
use std::process::Command;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, Turn};
use offhand_core::config::{self, Config, HarnessName};
use offhand_core::platform::Platform;
use serde_json::{Value, json};

use super::config_tests::Temporary;
use super::harness::Harness;
use super::run_streamed;
use super::session::Session;
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

/// The variable that tells the stand-in what to do.
const DOES: &str = "OFFHAND_TEST_SESSION_DOES";

const THIS: &str = "run::session_tests::a_stand_in_for_a_harness_that_stays";

/// Long enough for a program that answers at once on a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);

fn stand_in(does: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("this program"));
    command.args([THIS, "--exact", "--nocapture"]);
    command.env(DOES, does);
    command
}

/// Run as a test it does nothing. Started by `stand_in` it answers each line
/// of its standard input with a reply that says which process it is, how many
/// lines it has read, and the first word of the task. From the second line on
/// `ends` ends in place of answering, `twice` has closed the first one twice,
/// `error` closes it with an error and `mute` says nothing.
#[test]
fn a_stand_in_for_a_harness_that_stays() {
    let Ok(does) = std::env::var(DOES) else {
        return;
    };
    let mut out = io::stdout();
    for (at, line) in (1..).zip(io::stdin().lock().lines()) {
        let turn: Value = serde_json::from_str(&line.expect("text")).expect("a line of JSON");
        let said = turn["message"]["content"][0]["text"].as_str();
        let word = said.and_then(|said| said.split_whitespace().nth(2));
        let id = std::process::id();
        let result = json!({
            "type": "result", "subtype": "success", "is_error": does == "error" && at > 1,
            "result": format!("key {} {at} {}", id, word.unwrap_or_default()),
        });
        match does.as_str() {
            "ends" if at > 1 => std::process::exit(0),
            "mute" if at > 1 => continue,
            "twice" if at == 1 => writeln!(out, "{result}").expect("it prints"),
            _ => {}
        }
        writeln!(out, "{{\"type\":\"assistant\"}}\n{result}").expect("it prints");
        out.flush().expect("it prints");
    }
}

/// Asks `session` of a stand-in that does `does`: the process that answered,
/// how many turns it had heard, and the word.
fn ask(
    session: &mut Session,
    does: &str,
    rules: &str,
    word: &str,
) -> Result<(String, String, String), ModelError> {
    let said = format!("The task:\n{word}\n");
    let start = || stand_in(does);
    let wait = if does == "mute" {
        PATIENCE / 30
    } else {
        PATIENCE
    };
    let reply = session.reply(&start, rules, &said, wait, &mut || false)?;
    let mut parts = reply.split(' ').skip(1).map(str::to_owned);
    let mut next = || parts.next().unwrap_or_default();
    Ok((next(), next(), next()))
}

#[test]
fn one_program_answers_every_turn_until_its_rules_change() {
    let mut session = Session::default();
    let first = ask(&mut session, "stays", "RULES", "one").expect("a reply");
    assert_eq!((first.1.as_str(), first.2.as_str()), ("1", "one"));
    for (turn, word) in [("2", "two"), ("3", "three")] {
        let next = ask(&mut session, "stays", "RULES", word).expect("a reply");
        assert_eq!(next, (first.0.clone(), turn.to_owned(), word.to_owned()));
    }
    let other = ask(&mut session, "stays", "OTHER RULES", "four").expect("a reply");
    assert_ne!(other.0, first.0);
    assert_eq!(other.1, "1");
    drop(session);
    assert!(gone(&first.0) && gone(&other.0));
}

/// Whether the process `id` is gone. Only Linux says so here.
fn gone(id: &str) -> bool {
    !cfg!(target_os = "linux") || !std::path::Path::new("/proc").join(id).exists()
}

#[test]
fn a_program_that_closed_a_turn_nobody_asked_for_is_not_asked_again() {
    let mut session = Session::default();
    let first = ask(&mut session, "twice", "RULES", "one").expect("a reply");
    // The second line that closed the first turn is on its way by now.
    std::thread::sleep(Duration::from_millis(200));
    let second = ask(&mut session, "twice", "RULES", "two").expect("a reply");
    assert_ne!(second.0, first.0);
    assert_eq!((second.1.as_str(), second.2.as_str()), ("1", "two"));
}

#[test]
fn a_reply_that_failed_ends_the_program_and_the_next_one_starts_another() {
    for (does, says, transient) in [
        ("ends", "the harness ended before it had replied", true),
        ("mute", "the harness gave no reply in 2000 ms", true),
        ("error", "the harness answered with an error", false),
    ] {
        let mut session = Session::default();
        let first = ask(&mut session, does, "RULES", "one").expect("a reply");
        let begun = Instant::now();
        let error = ask(&mut session, does, "RULES", "two").expect_err(does);
        assert!(begun.elapsed() < PATIENCE, "{does}");
        let (ModelError::Transient(why) | ModelError::Final(why)) = &error;
        assert!(why.starts_with(says), "{does}: {why}");
        assert_eq!(matches!(error, ModelError::Transient(_)), transient);
        assert!(gone(&first.0), "{does}");
        let third = ask(&mut session, does, "RULES", "three").expect("a reply");
        assert_ne!(third.0, first.0);
    }
}

#[test]
fn the_persons_stop_ends_the_program_while_it_is_asked() {
    let mut session = Session::default();
    let first = ask(&mut session, "mute", "RULES", "one").expect("a reply");
    let start = || stand_in("mute");
    let mut looks = 0;
    let mut stopped = || {
        looks += 1;
        looks > 2
    };
    let error = session
        .reply(&start, "RULES", "The task:\ntwo", PATIENCE, &mut stopped)
        .expect_err("the person stopped it");
    assert!(matches!(&error, ModelError::Final(why) if why.contains("the person stopped")));
    assert!(gone(&first.0));
}

/// A model that asks the stand-in as `Harness` asks its program.
struct Asked(Session);

impl Model for Asked {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let start = || stand_in("stays");
        let (rules, said) = (turn.instructions, turn.message());
        let reply = self.0.reply(&start, rules, &said, PATIENCE, stopped)?;
        // Which turn of its session it was, as the reason of a line that runs.
        let turn = reply.split(' ').nth(2).unwrap_or_default().to_owned();
        Ok(if turn == "3" {
            "fail \"asked three times\"".to_owned()
        } else {
            format!("wait {turn}")
        })
    }
}

#[test]
fn a_run_asks_one_program_for_all_its_replies() {
    let config = Temporary::new("session.toml", "");
    let script = Temporary::new("session.txt", "");
    let line = ["run", "tidy up", "--app", "mail"].map(str::to_owned);
    let files = ["--config".to_owned(), config.path(), "--script".to_owned()];
    let line = line.into_iter().chain(files).chain([script.path()]);
    let Ok(Cli::Run(args)) = parse(line) else {
        panic!("the arguments of run parse");
    };
    let mut platform = desktop();
    let ran = run_streamed(
        &args,
        None,
        |_: &str| Asked(Session::default()),
        |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
    );
    let data = ran.expect("the run starts").to_json();
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(3), "{data}");
    assert_eq!(data["steps"][1]["said"], "wait 2");
    assert_eq!(data["end"]["state"], "failed");
}

#[test]
fn the_setting_is_for_the_harness_that_can() {
    let way = |name, session, standby| {
        let settings = config::Harness {
            name,
            session,
            standby,
            ..config::Harness::default()
        };
        let harness = Harness::new(&settings, Some(OsStr::new(""))).expect("a harness");
        let shown = format!("{harness:?}");
        ["Each", "Ahead", "One"]
            .into_iter()
            .find(|way| shown.contains(&format!("way: {way}(")))
            .expect("one of the three")
    };
    assert_eq!(way(HarnessName::Claude, false, true), "Ahead");
    assert_eq!(way(HarnessName::Claude, true, true), "One");
    assert_eq!(way(HarnessName::Claude, true, false), "One");
    assert_eq!(way(HarnessName::Claude, false, false), "Each");
    assert_eq!(way(HarnessName::Codex, true, true), "Each");
}
