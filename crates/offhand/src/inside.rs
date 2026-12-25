//! A session of offhand inside another program, without a process of its own.
//!
//! It is the server of `offhand mcp` with this program as its client, on a
//! thread of its own and over two pipes in place of the standard input and
//! output. So every rule of a session holds as it is: its mode, the safety
//! gate, the question that only the person answers, the stop key, the list
//! of agents and the windows other agents work.

use std::io::{self, BufRead as _, BufReader, PipeReader, PipeWriter, Write as _, pipe};
use std::path::PathBuf;
use std::thread::{self, JoinHandle};

use offhand_core::config::Config;
use offhand_core::desktop::Desktops;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use crate::args::McpArgs;
use crate::{config_file, mcp};

/// How a session is, as the options of `offhand mcp` say it.
#[derive(Debug, Default)]
pub struct Settings {
    /// None means what the config file says.
    pub mode: Option<Mode>,
    /// None means what the config file says.
    pub desktop: Option<Desktops>,
    /// None means the file `offhand` itself uses.
    pub config: Option<PathBuf>,
    /// What the program is called in the list of agents.
    pub name: String,
}

/// The way to the session, and back. The session ends when it is dropped.
pub struct Session {
    /// None once it is ending: the session goes when its input ends.
    to: Option<PipeWriter>,
    from: BufReader<PipeReader>,
    server: Option<JoinHandle<Result<(), Error>>>,
    asked: u64,
}

/// What a tool answered.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    /// Whether the tool did all it was asked. When not, `text` says why.
    pub done: bool,
}

impl Session {
    pub fn open(settings: Settings) -> Result<Self, Error> {
        let mut config = config_file::load(settings.config.as_deref())?;
        // A picture comes when it is asked for, and then in `tool`.
        config.screenshot.few_elements = 0;
        let args = McpArgs {
            mode: settings.mode,
            ..McpArgs::default()
        };
        let desktop = settings.desktop;
        Self::over(&settings.name, config, move |config, input, output| {
            mcp::serve_over(&args, desktop, false, config, (input, output))
        })
    }

    /// `open` with the server: `mcp::serve_over`, or a test's.
    pub(crate) fn over(
        name: &str,
        config: Config,
        serve: impl FnOnce(Config, &mut BufReader<PipeReader>, &mut PipeWriter) -> Result<(), Error>
        + Send
        + 'static,
    ) -> Result<Self, Error> {
        let failed =
            |error: io::Error| Error::new(ErrorCode::Io, format!("starting the session: {error}"));
        let (input, to) = pipe().map_err(failed)?;
        let (from, mut output) = pipe().map_err(failed)?;
        let server = thread::Builder::new()
            .name("offhand".to_owned())
            .spawn(move || serve(config, &mut BufReader::new(input), &mut output))
            .map_err(failed)?;
        let mut session = Self {
            to: Some(to),
            from: BufReader::new(from),
            server: Some(server),
            asked: 0,
        };
        let hello = json!({
            "protocolVersion": mcp::protocol::LEGACY[0],
            "capabilities": {},
            "clientInfo": { "name": name, "version": "" },
        });
        session.ask("initialize", &hello)?;
        Ok(session)
    }

    /// Calls a tool of the server and gives its text.
    pub fn text(&mut self, tool: &str, arguments: Value) -> Result<Answer, Error> {
        let result = self.tool(tool, arguments)?;
        let content = result["content"].as_array().into_iter().flatten();
        let texts: Vec<&str> = content.filter_map(|part| part["text"].as_str()).collect();
        Ok(Answer {
            text: texts.join("\n"),
            done: result["isError"] != true,
        })
    }

    /// Calls a tool of the server, as `tools/call` does, and gives its whole
    /// result.
    pub fn tool(&mut self, tool: &str, arguments: Value) -> Result<Value, Error> {
        self.ask(
            "tools/call",
            &json!({ "name": tool, "arguments": arguments }),
        )
    }

    fn ask(&mut self, method: &str, params: &Value) -> Result<Value, Error> {
        self.asked += 1;
        let request = json!({
            "jsonrpc": "2.0", "id": self.asked, "method": method, "params": params,
        });
        let mut line = String::new();
        let sent = match &mut self.to {
            Some(to) => writeln!(to, "{request}"),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        };
        // One request at a time, so the next line is its answer.
        let read = sent.and_then(|()| self.from.read_line(&mut line));
        if !matches!(read, Ok(1..)) {
            return Err(self.ended());
        }
        let mut reply: Value = serde_json::from_str(&line)
            .map_err(|error| Error::new(ErrorCode::Io, format!("the session's answer: {error}")))?;
        if let Some(refused) = reply["error"]["message"].as_str() {
            return Err(Error::new(ErrorCode::InvalidArgs, refused));
        }
        Ok(reply["result"].take())
    }

    /// Why there is no answer: the server is over.
    fn ended(&mut self) -> Error {
        self.to = None;
        match self.server.take().map(JoinHandle::join) {
            Some(Ok(Err(error))) => error,
            Some(Err(_)) => Error::new(ErrorCode::Io, "the session broke down"),
            Some(Ok(Ok(()))) | None => Error::new(ErrorCode::Io, "the session has ended"),
        }
    }
}

impl Drop for Session {
    /// Waits until the session is over: until then it holds its windows, and
    /// what it does on its way out is part of it.
    fn drop(&mut self) {
        self.to = None;
        _ = self.server.take().map(JoinHandle::join);
    }
}
