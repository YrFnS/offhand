//! `offhand mcp --desktop both`: one server with a session on the person's
//! desktop and one on the agent's own.
//!
//! A Windows platform on a desktop of its own takes its thread there, so
//! each session has a thread, with its platform and its `Holder`. The two
//! are made as those of two servers would be, `--desktop person` in the
//! server's mode and `--desktop own` in background mode, and every rule of
//! what may be done stays where it is, in them. What they share is what
//! the person has to see as one: the stops and the count of lines (`Side`),
//! and the place in the list of agents (`Seat::beside`).
//!
//! The reader here takes the messages and waits for nothing else. So a
//! `stop` holds from the moment it is read, for both sessions and for every
//! call from before it. What needs no session it answers itself, and the
//! rest it hands to the router, which has a thread of its own.
//!
//! The router says which session each call is for, and nothing else: by
//! `desktop`, by the number of the snapshot, or by who has the window. It
//! does not wait for the answer to a call. What it asks the sessions itself
//! it waits for only so long: one that hangs or broke down does not hold up
//! the other.

use std::io::{self, BufRead, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use offhand_core::agents::Seat;
use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Desktops};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::session::Side;
use serde_json::{Map, Value};

use super::holder::{Holder, Other, other};
use super::protocol::{self, Request, respond};
use super::{modern, tools};
use crate::agents;
use crate::args::Pick;

mod link;
mod taught;

pub use link::Made;
use link::{Link, Links, Output};
pub use taught::{DESKTOPS, taught};

/// Serves both sessions over `input` and `output` until `input` ends and
/// each has done what it was sent. `make` gives the platform for a desktop,
/// on the thread of its session.
pub fn serve(
    mode: Mode,
    config: &Config,
    (input, output): (&mut dyn BufRead, &mut (dyn Write + Send)),
    make: impl Fn(&Config, Desktop) -> Made + Sync,
) -> Result<(), Error> {
    let [person, own] = Side::pair();
    let side = person.clone();
    let front = Holder::new(mode, config)?.on_side(side.clone());
    // One agent of the list, whichever of the two works.
    let seat = agents::seat(config, "mcp", mode, Desktops::Both);
    let (output, make) = (&Output::new(output), &make);
    let served = thread::scope(|scope| {
        let start = |desktop: Desktop, mode, side| {
            let (link, work) = Link::new(desktop);
            let seat = seat.as_ref().map(Seat::beside);
            let thread = thread::Builder::new().name(desktop.as_str().to_owned());
            let session = move || {
                let holder = Holder::new(mode, config)
                    .and_then(|holder| holder.on_desktop(Some(desktop), desktop));
                // It is made as `front` was, which worked.
                if let Ok(holder) = holder {
                    work.run(holder.on_side(side), make(config, desktop), seat);
                }
            };
            Ok::<_, io::Error>((link, thread.spawn_scoped(scope, session)?))
        };
        // The person's desktop is worked in the server's mode, whichever
        // that is, and the agent's own in the one mode that goes there.
        let (person, on_persons) = start(Desktop::Person, mode, person)?;
        let (own, on_own) = start(Desktop::Own, Mode::Background, own)?;
        // How long the router waits for what it asks a session: a list of
        // windows or a look at a key, for which no app is asked anything.
        let patience = Duration::from_millis(u64::from(config.limits.request_millis)) * 2;
        let mut links = Links::new([person, own], patience);
        // Until each has its platform, or could not get one. With neither
        // the server acts on nothing, and is no agent of the list.
        let made = links.ask_both(|_, screen| screen.is_ok());
        let seat = seat.filter(|_| made != [Some(false), Some(false)]);
        let (calls, sent) = channel();
        let on_both = side.clone();
        let route = move || {
            // As the sessions' own are made.
            if let Ok(holder) = Holder::new(mode, config) {
                let router = Router {
                    refuses: holder.on_side(on_both),
                    links,
                    last: None,
                    output,
                };
                router.run(&sent);
            }
        };
        let router = thread::Builder::new().name("router".to_owned());
        let router = router.spawn_scoped(scope, route)?;
        let reader = Reader {
            front: front.placed(seat),
            side,
            initialized: false,
            calls,
            output,
        };
        let served = reader.run(input);
        // The way to the router went with the reader, and the links go with
        // the router, which ends the sessions. One that broke down told its
        // caller so.
        let routed = router.join();
        _ = (on_persons.join(), on_own.join());
        served.and(routed.map_err(|_| io::Error::other("the router broke down")))
    });
    served
        .and_then(|()| output.ended())
        .map_err(|error| Error::new(ErrorCode::Io, format!("serving MCP: {error}")))
}

/// What the reader hands to the router.
enum Call {
    /// A call for one of the two sessions, and how many stops there had
    /// been when it was read.
    OfOne(Request, usize),
    /// `status`, as its reply without what the two say.
    Status(Value),
    /// Another tool was called. After `stop` and `resume` each session says
    /// in the list what it does from now on.
    Other,
}

struct Reader<'a> {
    /// What answers a call that is for neither session alone. It has no
    /// platform, and shares the stops and the place in the list.
    front: Holder,
    side: Side,
    initialized: bool,
    calls: Sender<Call>,
    output: &'a Output<'a>,
}

impl Reader<'_> {
    fn run(mut self, input: &mut dyn BufRead) -> io::Result<()> {
        while let Some(request) = protocol::next(input)? {
            let call = match request {
                Ok(request) => self.answer(request),
                Err(reply) => {
                    self.output.write(&reply);
                    None
                }
            };
            let sent = call.is_none_or(|call| self.calls.send(call).is_ok());
            if !sent || self.output.failed() {
                break;
            }
        }
        Ok(())
    }

    /// Answers `request`, or gives what the router has to do for it.
    fn answer(&mut self, request: Request) -> Option<Call> {
        let called =
            request.method == "tools/call" && (self.initialized || modern::marks(&request.params));
        let name = request.params.get("name").and_then(Value::as_str);
        let name = name.filter(|_| called);
        let status = name == Some("status");
        let mut why = nothing();
        if matches!(name, Some("observe" | "act" | "unpause")) {
            match self.front.running() {
                Ok(()) => return Some(Call::OfOne(request, self.side.stops())),
                // Refused now, so that no later `resume` lets it through.
                Err(stopped) => why = stopped,
            }
        }
        let reply = respond(request, &mut self.initialized, &mut self.front, Err(&why));
        // One whose arguments were wrong is answered so.
        if status && reply.pointer("/result/isError") == Some(&false.into()) {
            return Some(Call::Status(reply));
        }
        self.output.write(&reply);
        called.then_some(Call::Other)
    }
}

struct Router<'a> {
    /// What answers a call that no session can be given, with the reason.
    /// It has no platform and does nothing else.
    refuses: Holder,
    links: Links<'a>,
    /// The desktop of the call that a session was sent last.
    last: Option<Desktop>,
    output: &'a Output<'a>,
}

/// The desktop a call is for, and what its session is told of the other.
type Place = (Desktop, Other);

impl Router<'_> {
    fn run(mut self, calls: &Receiver<Call>) {
        for call in calls {
            if self.output.failed() {
                break;
            }
            match call {
                Call::OfOne(request, stops) => self.send(request, stops),
                Call::Status(reply) => self.status(reply),
                Call::Other => {
                    for link in self.links.both() {
                        link.send(|holder, _| holder.tell());
                    }
                }
            }
        }
    }

    /// Sends a call to the session it is for, which answers it.
    fn send(&mut self, request: Request, stops: usize) {
        let place = self.place(&request);
        let place = place.and_then(|place| self.reach(place.0).map(|()| place));
        match place {
            Ok((desktop, known)) => {
                self.last = Some(desktop);
                let link = self.links.on(desktop);
                link.call(request, known, stops, self.output);
            }
            Err(error) => {
                let reply = respond(request, &mut true, &mut self.refuses, Err(&error));
                self.output.write(&reply);
            }
        }
    }

    fn place(&mut self, request: &Request) -> Result<Place, Error> {
        let none = Map::new();
        let arguments = request.params.get("arguments").and_then(Value::as_object);
        let arguments = arguments.unwrap_or(&none);
        match request.params.get("name").and_then(Value::as_str) {
            Some("observe") => self.window(arguments),
            // One with no number is told so on the agent's own desktop, and
            // so is 0, with which that begins.
            Some("act") => {
                let number = arguments.get("snapshot").and_then(Value::as_u64);
                Ok((number.map_or(Desktop::Own, Side::of), Other::Unasked))
            }
            // Only the person's own input pauses a session.
            Some(_) | None => Ok((Desktop::Person, Other::Unasked)),
        }
    }

    /// Where the window is that an `observe` with these `arguments` reads.
    fn window(&mut self, arguments: &Map<String, Value>) -> Result<Place, Error> {
        let named = arguments.get("desktop").and_then(Value::as_str);
        if let Some(desktop) = named.and_then(|named| named.parse().ok()) {
            return Ok((desktop, Other::Unasked));
        }
        let Some(pick) = tools::picked(arguments) else {
            // Either session says what is wrong with them.
            return Ok((Desktop::Own, Other::Unasked));
        };
        // One that names no window goes where the call before it went, or
        // else to the other, if that one has a window or opened an app.
        let last = self.last.map(|last| [last, other(last)]);
        let mut last = last.into_iter().flatten();
        let last = last.find(|desktop| self.links.on(*desktop).in_use());
        if let (Pick::Keyboard, Some(last)) = (&pick, last) {
            return Ok((last, Other::Unasked));
        }
        let answers = self.links.ask_both(move |holder, screen| {
            let platform = screen.map_err(Error::clone)?;
            holder.has(platform, &pick)
        });
        choose(answers).ok_or_else(|| self.links.on(Desktop::Own).silence())
    }

    /// An error when the session on `desktop` cannot be given a call. A
    /// press of the stop key that only the other session's watch saw stops
    /// this one too, so that one looks first. While it works on a call it
    /// looks by itself.
    fn reach(&mut self, desktop: Desktop) -> Result<(), Error> {
        let until = self.links.until();
        let there = self.links.on(other(desktop));
        if there.at_rest() {
            let looked =
                there.ask(|holder, screen| _ = screen.map(|platform| holder.look(platform)));
            there.answer(looked, until);
        }
        let link = self.links.on(desktop);
        if link.silent() {
            return Err(link.silence());
        }
        Ok(())
    }

    /// Answers with what each session says of itself.
    fn status(&mut self, mut reply: Value) {
        let said = self.links.ask_both(|holder, screen| {
            let said = match screen {
                Ok(platform) => holder.status_after_look(platform),
                Err(error) => {
                    let named = holder.desktop().named();
                    format!("{named} cannot be used: {}", tools::coded(error))
                }
            };
            holder.tell();
            said
        });
        let said: Vec<String> = (self.links.both().iter().zip(said))
            .map(|(link, said)| said.unwrap_or_else(|| tools::coded(&link.silence())))
            .collect();
        if let Some(text) = reply.pointer_mut("/result/content/0/text") {
            *text = said.join("\n\n").into();
        }
        self.output.write(&reply);
    }
}

/// What the front answers from, which has no screen of its own. No call it
/// is given asks for one.
fn nothing() -> Error {
    Error::new(ErrorCode::Io, "no desktop was asked")
}

/// The desktop of a window by what the sessions say, the one on the
/// person's desktop first, of whether they have it. When both do it is the
/// agent's own. None when the agent's own does not answer: it may have the
/// window, and the person's is not read in its place without a word.
fn choose([person, own]: [Option<Result<bool, Error>>; 2]) -> Option<Place> {
    let known = |answer: Option<Result<bool, Error>>| match answer {
        Some(Ok(true)) => Other::HasOne,
        Some(Ok(false)) => Other::HasNone,
        Some(Err(error)) => Other::Unknown(error.message),
        None => Other::Unknown("it does not answer".to_owned()),
    };
    match (person, own) {
        (_, None) => None,
        (person, Some(Ok(true))) => Some((Desktop::Own, known(person))),
        (Some(Ok(true)), own) | (Some(Ok(false)), own @ Some(Err(_))) => {
            Some((Desktop::Person, known(own)))
        }
        // Found nowhere: the agent's own desktop says how to begin there.
        (person, Some(Ok(false) | Err(_))) => Some((Desktop::Own, known(person))),
    }
}
