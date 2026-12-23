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
//! The router here reads the messages and says which session each is for,
//! and nothing else: by `desktop`, by the number of the snapshot, or by who
//! has the window. It does not wait for the answer to a call, so `stop` is
//! taken while a session works. What it asks the sessions itself it waits
//! for only so long: one that hangs or broke down does not hold up the
//! other.

use std::io::{self, BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::agents::Seat;
use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Desktops};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::session::Side;
use serde_json::{Map, Value};

use super::holder::{Holder, Other, other};
use super::protocol::{self, Request, Screen, respond};
use super::{modern, tools};
use crate::agents;
use crate::args::Pick;

mod link;
mod taught;

pub use link::Made;
use link::{Link, Output, Owed};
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
    let front = Holder::new(mode, config)?.on_side(person.clone());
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
        let router = Router {
            front: front.placed(seat),
            initialized: false,
            links: [person, own],
            last: Arc::default(),
            output,
            patience: Duration::from_millis(u64::from(config.limits.request_millis)) * 2,
        };
        let served = router.run(input);
        // The links went with the router, which ends the sessions. One that
        // broke down told its caller so.
        _ = (on_persons.join(), on_own.join());
        served
    });
    served
        .and_then(|()| output.ended())
        .map_err(|error| Error::new(ErrorCode::Io, format!("serving MCP: {error}")))
}

struct Router<'a> {
    /// What answers a call that is for neither session alone. It has no
    /// platform, and shares the stops and the place in the list.
    front: Holder,
    initialized: bool,
    /// The person's desktop, then the agent's own.
    links: [Link<'a>; 2],
    /// The desktop of the latest call to a session that has a window.
    last: Arc<Mutex<Option<Desktop>>>,
    output: &'a Output<'a>,
    /// How long it waits for what it asks a session: a list of windows or a
    /// look at a key, for which no app is asked anything.
    patience: Duration,
}

/// The desktop a call is for, and what its session is told of the other.
type Place = (Desktop, Other);

impl<'a> Router<'a> {
    fn run(mut self, input: &mut dyn BufRead) -> io::Result<()> {
        // Until each has its platform, or could not get one. With neither
        // the server acts on nothing, and is no agent of the list.
        let made = self.ask_both(|_, screen| screen.is_ok());
        if made == [Some(false), Some(false)] {
            self.front.leaves_the_list();
        }
        while let Some(request) = protocol::next(input)? {
            match request {
                Ok(request) => self.route(request),
                Err(reply) => self.output.write(&reply),
            }
            if self.output.failed() {
                break;
            }
        }
        Ok(())
    }

    fn route(&mut self, request: Request) {
        let none = Map::new();
        let arguments = request.params.get("arguments").and_then(Value::as_object);
        let arguments = arguments.unwrap_or(&none);
        let called =
            request.method == "tools/call" && (self.initialized || modern::marks(&request.params));
        let name = request.params.get("name").and_then(Value::as_str);
        match name.filter(|_| called) {
            Some("observe") => match self.place(arguments) {
                Ok(place) => self.send(place, request),
                Err(error) => self.answer(request, &error),
            },
            // One with no number is told so on the agent's own desktop, and
            // so is 0, with which that begins.
            Some("act") => {
                let number = arguments.get("snapshot").and_then(Value::as_u64);
                let desktop = number.map_or(Desktop::Own, Side::of);
                self.send((desktop, Other::Unasked), request);
            }
            // Only the person's own input pauses a session.
            Some("unpause") => self.send((Desktop::Person, Other::Unasked), request),
            Some("status") => self.status(request),
            Some(_) | None => {
                self.answer(request, &nothing());
                // After `stop` and `resume` each says in the list what it
                // does from now on.
                for link in self.links.iter().filter(|_| called) {
                    link.send(|holder, _| holder.tell());
                }
            }
        }
    }

    /// Where the window is that an `observe` with these `arguments` reads.
    fn place(&mut self, arguments: &Map<String, Value>) -> Result<Place, Error> {
        let named = arguments.get("desktop").and_then(Value::as_str);
        if let Some(desktop) = named.and_then(|named| named.parse().ok()) {
            return Ok((desktop, Other::Unasked));
        }
        let Some(pick) = tools::picked(arguments) else {
            // Either session says what is wrong with them.
            return Ok((Desktop::Own, Other::Unasked));
        };
        let last = *self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Pick::Keyboard, Some(last)) = (&pick, last) {
            return Ok((last, Other::Unasked));
        }
        let answers = self.ask_both(move |holder, screen| {
            let platform = screen.map_err(Error::clone)?;
            holder.has(platform, &pick)
        });
        choose(answers).ok_or_else(|| self.link(Desktop::Own).silence())
    }

    /// Sends a call to the session on one desktop, which answers it.
    fn send(&mut self, (desktop, known): Place, request: Request) {
        // A press of the stop key that only the other session's watch saw
        // stops this one too. While it works it looks by itself.
        let there = self.link(other(desktop));
        let looked = (there.idle())
            .then(|| there.ask(|holder, screen| _ = screen.map(|platform| holder.look(platform))));
        let until = Instant::now() + self.patience;
        self.link(other(desktop)).answer(looked.flatten(), until);
        let (output, last) = (self.output, self.last.clone());
        let link = self.link(desktop);
        if link.silent() {
            let silence = link.silence();
            return self.answer(request, &silence);
        }
        let owed = Owed {
            id: Some(request.id.clone()),
            desktop,
            output,
        };
        link.send(move |holder, screen| {
            if output.failed() {
                return;
            }
            holder.elsewhere(known);
            let reply = respond(request, &mut true, holder, screen);
            if holder.is_bound() {
                *last.lock().unwrap_or_else(PoisonError::into_inner) = Some(desktop);
            }
            owed.pay(&reply);
        });
    }

    /// Answers with what each session says of itself.
    fn status(&mut self, request: Request) {
        let said = self.ask_both(|holder, screen| {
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
        let links = self.links.iter();
        let said: Vec<String> = (links.zip(said))
            .map(|(link, said)| said.unwrap_or_else(|| tools::coded(&link.silence())))
            .collect();
        let mut reply = self.front_says(request, &nothing());
        // Unless its arguments were wrong.
        if reply.pointer("/result/isError") == Some(&false.into())
            && let Some(text) = reply.pointer_mut("/result/content/0/text")
        {
            *text = said.join("\n\n").into();
        }
        self.output.write(&reply);
    }

    /// Answers a call that is for neither session, or not for the one it is
    /// for, because of `error`.
    fn answer(&mut self, request: Request, error: &Error) {
        let reply = self.front_says(request, error);
        self.output.write(&reply);
    }

    fn front_says(&mut self, request: Request, error: &Error) -> Value {
        respond(request, &mut self.initialized, &mut self.front, Err(error))
    }

    fn link(&mut self, desktop: Desktop) -> &mut Link<'a> {
        let [person, own] = &mut self.links;
        match desktop {
            Desktop::Person => person,
            Desktop::Own => own,
        }
    }

    /// What each session answers, the one on the person's desktop first.
    /// None for one that is silent.
    fn ask_both<T: Send + 'a>(
        &mut self,
        ask: impl Fn(&mut Holder, Screen<'_>) -> T + Clone + Send + 'a,
    ) -> [Option<T>; 2] {
        // Both before either is waited for, so that the waits are one.
        let [person, own] = &mut self.links;
        let asked = (person.ask(ask.clone()), own.ask(ask));
        let until = Instant::now() + self.patience;
        [person.answer(asked.0, until), own.answer(asked.1, until)]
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
