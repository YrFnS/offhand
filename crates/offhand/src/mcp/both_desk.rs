//! A server on both desktops for the tests, each desktop a scripted one
//! that the test sees and disturbs while the server works it on a thread of
//! its own, and a client that waits for each reply.

use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, WindowChange};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::perception::{Capabilities, Role};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, OpenTarget, PersonInput, PersonWatch, Placed,
    Platform, Posted, RawElement, Started, Window, WindowHandle,
};
use serde_json::{Value, json};

use super::both;
use super::test_client::{hello, request};
use crate::agents_tests::Scratch;
use crate::test_desktop::{bare, desktop, window};

/// What a test sees of a desktop, and does to it.
#[derive(Default)]
pub struct Seen {
    /// Everything that was done there, and every question asked, oldest
    /// first. Reads are not listed.
    done: Mutex<Vec<String>>,
    presses: Mutex<Vec<Instant>>,
    /// Reading the desktop waits while a test holds this.
    pub hangs: Mutex<()>,
    /// A read of the desktop began, whether it waits or not.
    pub reads: AtomicBool,
    /// The next read of the desktop breaks its session down.
    pub breaks: AtomicBool,
    /// A question to the person waits while a test holds this.
    pub asks: Mutex<()>,
    /// The person says yes to every question, which nobody answers else.
    pub yes: AtomicBool,
    /// The person uses their mouse, which the next look for it sees.
    pub moves: AtomicBool,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Seen {
    pub fn done(&self) -> Vec<String> {
        lock(&self.done).clone()
    }

    /// The person presses the stop key as often as stops a session.
    pub fn press_stop_key(&self) {
        let presses = usize::from(Config::default().safety.stop_presses);
        lock(&self.presses).extend(vec![Instant::now(); presses]);
    }

    fn read(&self) {
        self.reads.store(true, SeqCst);
        drop(lock(&self.hangs));
        assert!(!self.breaks.load(SeqCst), "scripted to break down");
    }

    fn note(&self, done: String) {
        lock(&self.done).push(done);
    }
}

struct Desk {
    fake: FakePlatform,
    seen: Arc<Seen>,
}

impl Platform for Desk {
    offhand_core::lacks!(capture, apps, displays);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.seen.read();
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.seen.read();
        self.fake.snapshot(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.fake.focused(window)
    }

    fn window(&mut self, window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        self.fake.window(window, to)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.fake.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.seen.note(format!("{action:?} {}", element.0));
        self.fake.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.seen.note(format!("{event:?}"));
        self.fake.input(event)
    }

    fn pointer(&mut self) -> Result<(i32, i32), Error> {
        self.fake.pointer()
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.seen.note(format!("asked {question}"));
        drop(lock(&self.seen.asks));
        if self.seen.yes.load(SeqCst) {
            return Ok(Answer::Yes);
        }
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)?;
        Ok(std::mem::take(&mut *lock(&self.seen.presses)))
    }

    fn person_input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        if self.seen.moves.swap(false, SeqCst) {
            self.fake.person().acts_after(0, Duration::ZERO);
        }
        self.fake.person_input(watch)
    }

    fn open(&mut self, target: &OpenTarget, names: usize) -> Result<(), Error> {
        self.seen.note(format!("{target:?}"));
        self.fake.open(target, names)
    }

    fn started(&self, name: Option<&str>) -> Option<Started> {
        // As on Windows, where no app is called by an address.
        let address = name.is_some_and(|name| name.contains("://"));
        self.fake.started(name).filter(|_| !address)
    }

    fn post(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        self.seen.note(format!("{what:?} {}", window.0));
        self.fake.post(window, what)
    }

    fn shown_to_person(&mut self) -> bool {
        self.fake.shown_to_person()
    }
}

/// The agent's own desktop: empty, with an app `Mail` to open. Its window
/// has the button #2 "Go", the button #3 "Send" and the field #4 "To". The
/// app `Notepad`, whose windows would be listed as `npp`, opens there too
/// and shows none, and so does the browser of an address, `edge`.
fn agents_own() -> FakePlatform {
    let node = |handle, role, name: &str, press| {
        let mut node = RawElement::new(ElementHandle(handle), role, name);
        node.capabilities = Capabilities {
            press,
            set_value: !press,
            ..Capabilities::default()
        };
        node
    };
    let mut tree = bare("Mine");
    tree.children = vec![
        node(21, Role::Button, "Go", true),
        node(22, Role::Button, "Send", true),
        node(23, Role::TextField, "To", false),
    ];
    let mut own = FakePlatform::new();
    own.set_installed(&["Mail", "Notepad"]);
    own.set_program("Notepad", "npp");
    own.set_program("https://example.com", "edge");
    own.brings("Mail", Duration::ZERO, window(203, "mail", "Mine"), tree);
    own
}

/// A server on both desktops, before it is started.
pub struct Server {
    pub mode: Mode,
    pub config: Config,
    pub folder: Scratch,
    /// What happened on the person's desktop, which is `desktop()`.
    pub person: Arc<Seen>,
    pub own: Arc<Seen>,
    /// The desktops no platform can be made for, and why.
    pub without: Vec<(Desktop, Error)>,
}

impl Server {
    pub fn new(name: &str) -> Self {
        let folder = Scratch::new(name);
        let mut config = folder.config();
        // A result here is its text, and no line about a picture.
        config.screenshot.few_elements = 0;
        Self {
            mode: Mode::Background,
            config,
            folder,
            person: Arc::default(),
            own: Arc::default(),
            without: Vec::new(),
        }
    }

    /// The agents of the list, as `offhand agents --json` gives them.
    pub fn listed(&self) -> Vec<Value> {
        let data = self.folder.show().1;
        data["agents"].as_array().unwrap().clone()
    }

    fn made(&self, on: Desktop) -> both::Made {
        if let Some((_, why)) = self.without.iter().find(|(without, _)| *without == on) {
            return Err(why.clone());
        }
        let (fake, seen) = match on {
            Desktop::Person => (desktop(), &self.person),
            Desktop::Own => (agents_own(), &self.own),
        };
        let seen = seen.clone();
        Ok((Box::new(Desk { fake, seen }), None))
    }

    /// `serve`, for a `test` that begins after the handshake.
    pub fn run<T>(&self, test: impl FnOnce(&mut Client) -> T) -> T {
        self.serve(|client| {
            client.greet();
            test(client)
        })
    }

    /// Runs `test` as the client of this server until it hangs up, and
    /// checks that the server then ends well.
    pub fn serve<T>(&self, test: impl FnOnce(&mut Client) -> T) -> T {
        let ((lines, input), (output, replies)) = (channel(), channel());
        thread::scope(|scope| {
            let server = scope.spawn(move || {
                let mut input = BufReader::new(Lines(input));
                let mut output = Replies(output, Vec::new());
                let io = (&mut input as _, &mut output as _);
                both::serve(self.mode, &self.config, io, |_, desktop| self.made(desktop))
            });
            let mut client = Client {
                lines,
                replies,
                early: BTreeMap::new(),
                sent: 0,
            };
            let tested = test(&mut client);
            drop(client);
            assert_eq!(server.join().unwrap(), Ok(()));
            tested
        })
    }
}

struct Lines(Receiver<String>);

impl Read for Lines {
    /// One line a call. The reader's buffer is longer than any of them.
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.recv().map_or(Ok(0), |line| {
            into[..line.len()].copy_from_slice(line.as_bytes());
            Ok(line.len())
        })
    }
}

struct Replies(Sender<Value>, Vec<u8>);

impl Write for Replies {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.1.extend(bytes);
        Ok(bytes.len())
    }

    /// Each reply is one line, and is flushed by itself.
    fn flush(&mut self) -> io::Result<()> {
        let reply = serde_json::from_slice(&std::mem::take(&mut self.1))?;
        self.0.send(reply).map_err(io::Error::other)
    }
}

pub struct Client {
    lines: Sender<String>,
    replies: Receiver<Value>,
    /// Replies that came before the one a test waits for.
    early: BTreeMap<u64, Value>,
    sent: u64,
}

impl Client {
    /// The handshake.
    pub fn greet(&mut self) {
        self.lines.send(format!("{}\n", hello())).unwrap();
        self.reply(0);
    }

    /// Sends a request and does not wait for the reply. Returns its id.
    pub fn send(&mut self, method: &str, params: Value) -> u64 {
        self.sent += 1;
        let line = format!("{}\n", request(self.sent, method, params));
        self.lines.send(line).unwrap();
        self.sent
    }

    /// The reply to the request `id`, which comes soon or the test fails.
    pub fn reply(&mut self, id: u64) -> Value {
        while !self.early.contains_key(&id) {
            let reply = self.replies.recv_timeout(Duration::from_secs(30));
            let reply: Value = reply.unwrap_or_else(|_| panic!("no reply to {id}"));
            self.early.insert(reply["id"].as_u64().unwrap(), reply);
        }
        self.early.remove(&id).unwrap()
    }

    pub fn call_later(&mut self, tool: &str, arguments: Value) -> u64 {
        self.send(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )
    }

    /// The text of the result of the call `id` and whether it reports a
    /// failure.
    pub fn result(&mut self, id: u64) -> (String, bool) {
        let reply = self.reply(id);
        let text = reply.pointer("/result/content/0/text").unwrap_or(&reply);
        let text = text
            .as_str()
            .map_or_else(|| text.to_string(), str::to_owned);
        (text, reply["result"]["isError"] != false)
    }

    pub fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let id = self.call_later(tool, arguments);
        self.result(id)
    }

    /// The text of a call that works.
    pub fn works(&mut self, tool: &str, arguments: Value) -> String {
        let (text, failed) = self.call(tool, arguments);
        assert!(!failed, "{tool}: {text}");
        text
    }

    /// The text of a call that fails.
    pub fn fails(&mut self, tool: &str, arguments: Value) -> String {
        let (text, failed) = self.call(tool, arguments);
        assert!(failed, "{tool}: {text}");
        text
    }

    /// `act`, which works or not.
    pub fn act(&mut self, snapshot: u64, commands: &str) -> (String, bool) {
        self.call("act", json!({ "snapshot": snapshot, "commands": commands }))
    }

    /// Opens the app on the agent's own desktop. Its snapshot is 2.
    pub fn open_mail(&mut self) {
        let (text, failed) = self.act(0, "open \"Mail\"");
        assert!(!failed && text.contains("\nsnapshot 2\n"), "{text}");
    }

    /// Reads the person's window. The first time its snapshot is 1.
    pub fn read_persons(&mut self) -> String {
        self.works("observe", json!({ "app": "mail", "desktop": "person" }))
    }
}
