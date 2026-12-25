//! A harness asked over the Agent Client Protocol: what it is sent, what of
//! what it tells is the reply, and that the first word of a tool ends it. The
//! harness is this test program again (see `a_stand_in_that_speaks_acp`), so no
//! test asks a real one.

use std::ffi::OsStr;
use std::io::{self, BufRead as _, Write as _};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, Turn};
use offhand_core::config::{self, Config, HarnessName};
use offhand_core::platform::Platform;
use serde_json::{Value, json};

use super::acp::{Acp, speaks};
use super::config_tests::Temporary;
use super::harness::Harness;
use super::run_streamed;
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

/// The variable that tells the stand-in what to do.
const DOES: &str = "OFFHAND_TEST_ACP_DOES";

const THIS: &str = "run::acp_tests::a_stand_in_that_speaks_acp";

/// Long enough for a program that answers at once on a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);

fn stand_in(does: &str, folder: &Path) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("this program"));
    command.args([THIS, "--exact", "--nocapture"]);
    command.env(DOES, does).current_dir(folder);
    command
}

/// An update of the session `s1`.
fn update(kind: &str, more: Value) -> Value {
    let mut update = more;
    update["sessionUpdate"] = kind.into();
    let params = json!({ "sessionId": "s1", "update": update });
    json!({ "jsonrpc": "2.0", "method": "session/update", "params": params })
}

/// Run as a test it does nothing. Started by `stand_in` it is a harness that
/// speaks the protocol, and holds what it is sent to it. The reply to a turn
/// says which process it is, which session, how many turns and blocks it has
/// had, and the last word of the turn; it comes in two pieces, with the model's
/// thinking before them. What else it does is named by `DOES`.
#[test]
fn a_stand_in_that_speaks_acp() {
    let Ok(does) = std::env::var(DOES) else {
        return;
    };
    let says = |message: &Value| {
        let mut out = io::stdout();
        writeln!(out, "{message}").expect("it prints");
        out.flush().expect("it prints");
    };
    let (mut sessions, mut turns) = (0, 0);
    for line in io::stdin().lock().lines() {
        let sent: Value = serde_json::from_str(&line.expect("text")).expect("a line of JSON");
        assert_eq!(sent["jsonrpc"], "2.0");
        let params = &sent["params"];
        let result = match sent["method"].as_str().expect("a request") {
            "initialize" => {
                assert_eq!(params["protocolVersion"], 1);
                let can = &params["clientCapabilities"];
                assert_eq!(can["fs"]["readTextFile"], false);
                assert_eq!(can["fs"]["writeTextFile"], false);
                assert_eq!(can["terminal"], false);
                let version = if does == "version" { 2 } else { 1 };
                json!({ "protocolVersion": version, "agentCapabilities": {} })
            }
            "session/new" => {
                assert_eq!(params["mcpServers"], json!([]));
                let folder = Path::new(params["cwd"].as_str().expect("a folder"));
                assert!(folder.is_absolute());
                let held = std::fs::read_dir(folder).expect("the folder is there");
                assert_eq!(held.count(), 0);
                if does == "sign-in" || does == "odd-error" {
                    let code = if does == "sign-in" {
                        json!(-32000)
                    } else {
                        json!("SECRET")
                    };
                    let error = json!({ "code": code, "message": "SECRET" });
                    says(&json!({ "jsonrpc": "2.0", "id": sent["id"], "error": error }));
                    continue;
                }
                sessions += 1;
                json!({ "sessionId": format!("s{sessions}") })
            }
            "session/prompt" => {
                turns += 1;
                let blocks = params["prompt"].as_array().expect("blocks");
                let said = blocks.last().and_then(|block| block["text"].as_str());
                let word = said.and_then(|said| said.split_whitespace().last());
                let word = word.unwrap_or_default();
                let session = params["sessionId"].as_str().expect("a session");
                let chunk = |text: String| {
                    update(
                        "agent_message_chunk",
                        json!({ "content": { "type": "text", "text": text } }),
                    )
                };
                let thinks = json!({ "content": { "type": "text", "text": "click #9" } });
                says(&update("agent_thought_chunk", thinks));
                says(&chunk(format!(
                    "key {} {session} {turns} ",
                    std::process::id()
                )));
                match does.as_str() {
                    "tool" => says(&update(
                        "tool_call",
                        json!({ "toolCallId": "1", "title": "ls" }),
                    )),
                    "asks" => says(&json!({
                        "jsonrpc": "2.0", "id": 7, "method": "session/request_permission",
                        "params": { "sessionId": session, "options": [] },
                    })),
                    "new-kind" => says(&update("telepathy", json!({}))),
                    "mute" if turns > 1 => continue,
                    "ends" if turns > 1 => std::process::exit(0),
                    _ => {}
                }
                says(&chunk(format!("{} {word}", blocks.len())));
                let stop = match does.as_str() {
                    "cut" => "max_tokens",
                    "refuses" => "refusal",
                    "stops" => "max_turn_requests",
                    _ => "end_turn",
                };
                json!({ "stopReason": stop })
            }
            other => panic!("the stand-in does not know `{other}`"),
        };
        says(&json!({ "jsonrpc": "2.0", "id": sent["id"], "result": result }));
        if does == "later" && turns == 1 {
            says(&update("tool_call", json!({ "toolCallId": "1" })));
        }
    }
}

/// The words of the reply after the first: the process, the session, how many
/// turns that process had, how many blocks this one had, and its last word.
fn ask(acp: &mut Acp, does: &str, rules: &str, word: &str) -> Result<Vec<String>, ModelError> {
    let start = |folder: &Path| stand_in(does, folder);
    let wait = if does == "mute" {
        PATIENCE / 30
    } else {
        PATIENCE
    };
    let reply = acp.reply(&start, rules, &format!("say {word}"), wait, &mut || false)?;
    Ok(reply.split(' ').skip(1).map(str::to_owned).collect())
}

#[test]
fn one_session_answers_every_turn_and_is_told_the_rules_once() {
    let mut acp = Acp::default();
    let first = ask(&mut acp, "good", "RULES", "one").expect("a reply");
    assert_eq!(first[1..], ["s1", "1", "2", "one"]);
    let second = ask(&mut acp, "good", "RULES", "two").expect("a reply");
    assert_eq!(second[1..], ["s1", "2", "1", "two"]);
    // Other rules begin a session of their own, in the same program.
    let third = ask(&mut acp, "good", "OTHER RULES", "three").expect("a reply");
    assert_eq!(third[1..], ["s2", "3", "2", "three"]);
    assert!(first[0] == second[0] && second[0] == third[0]);
    drop(acp);
    assert!(gone(&first[0]));
}

/// Whether the process `id` is gone. Only Linux says so here.
fn gone(id: &str) -> bool {
    !cfg!(target_os = "linux") || !Path::new("/proc").join(id).exists()
}

#[test]
fn a_harness_that_uses_a_tool_or_asks_to_is_ended_and_gives_no_reply() {
    for (does, says) in [
        ("tool", "the harness told of `tool_call`"),
        ("asks", "the harness asked for `session/request_permission`"),
        ("new-kind", "the harness told of `telepathy`"),
    ] {
        let mut acp = Acp::default();
        let error = ask(&mut acp, does, "RULES", "one").expect_err(does);
        assert!(
            matches!(&error, ModelError::Final(why) if why.starts_with(says)),
            "{does}: {error:?}"
        );
    }
    // One that is told of after a turn ends the run at the next.
    let mut acp = Acp::default();
    ask(&mut acp, "later", "RULES", "one").expect("a reply");
    std::thread::sleep(Duration::from_millis(200));
    let error = ask(&mut acp, "later", "RULES", "two").expect_err("a tool was used");
    assert!(matches!(&error, ModelError::Final(why) if why.contains("`tool_call`")));
}

#[test]
fn what_is_no_whole_reply_is_none() {
    for (does, says) in [
        ("cut", "the reply was cut off"),
        ("refuses", "the harness's model refused"),
        ("stops", "the reply did not end as a whole one does"),
        ("version", "the harness speaks version 2"),
        (
            "sign-in",
            "the harness answered `session/new` with the error -32000",
        ),
        (
            "odd-error",
            "the harness answered `session/new` with the error. offhand reads none",
        ),
    ] {
        let error = ask(&mut Acp::default(), does, "RULES", "one").expect_err(does);
        let ModelError::Final(why) = &error else {
            panic!("{does}: {error:?}");
        };
        assert!(why.starts_with(says), "{does}: {why}");
        assert!(!why.contains("SECRET"));
    }
    for (does, says) in [
        ("mute", "the harness gave no reply in 2000 ms"),
        ("ends", "the harness ended before it had replied"),
    ] {
        let mut acp = Acp::default();
        let first = ask(&mut acp, does, "RULES", "one").expect("a reply");
        let begun = Instant::now();
        let error = ask(&mut acp, does, "RULES", "two").expect_err(does);
        assert!(
            matches!(&error, ModelError::Transient(why) if why.starts_with(says)),
            "{does}: {error:?}"
        );
        assert!(begun.elapsed() < PATIENCE && gone(&first[0]));
        // The next turn is asked of a new program.
        assert!(ask(&mut acp, does, "RULES", "three").is_ok());
    }
}

#[test]
fn opencode_is_started_with_every_tool_denied_and_no_text_in_an_argument() {
    let opencode = speaks(HarnessName::Opencode).expect("it speaks the protocol");
    let command = opencode.command(Path::new("/bin/opencode"), "openai/some", Path::new("/tmp"));
    assert_eq!(command.get_program(), "/bin/opencode");
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["acp"]);
    assert_eq!(command.get_current_dir(), Some(Path::new("/tmp")));
    let variables: Vec<_> = command.get_envs().collect();
    let [(name, Some(settings))] = variables.as_slice() else {
        panic!("{variables:?}");
    };
    assert_eq!(*name, "OPENCODE_CONFIG_CONTENT");
    let settings: Value = serde_json::from_str(settings.to_str().expect("text")).expect("JSON");
    let wanted = json!({
        "permission": { "*": "deny" }, "share": "disabled", "autoupdate": false,
        "model": "openai/some",
    });
    assert_eq!(settings, wanted);
    // Its own choice of a model is none that offhand names.
    let settings = config::Harness {
        name: HarnessName::Opencode,
        ..config::Harness::default()
    };
    let harness = Harness::new(&settings, Some(OsStr::new(""))).expect("a harness");
    assert!(format!("{harness:?}").contains("way: Acp("));
    let config = Config::from_toml("[harness]\nname = \"opencode\"").expect("a valid config");
    assert_eq!(config.harness.name.word(), "opencode");
}

/// A model that asks the stand-in as `Harness` asks its program.
struct Asked(Acp);

impl Model for Asked {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let start = |folder: &Path| stand_in("good", folder);
        let (rules, said) = (turn.instructions, turn.message());
        let reply = self.0.reply(&start, rules, &said, PATIENCE, stopped)?;
        let turn = reply.split(' ').nth(3).unwrap_or_default().to_owned();
        Ok(if turn == "3" {
            "fail \"asked three times\"".to_owned()
        } else {
            format!("wait {turn}")
        })
    }
}

#[test]
fn a_run_has_one_session_for_all_its_replies() {
    let config = Temporary::new("acp.toml", "");
    let script = Temporary::new("acp.txt", "");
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
        |_: &str| Asked(Acp::default()),
        |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
    );
    let data = ran.expect("the run starts").to_json();
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(3), "{data}");
    assert_eq!(data["steps"][1]["said"], "wait 2");
    assert_eq!(data["end"]["state"], "failed");
}
