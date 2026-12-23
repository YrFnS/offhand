//! The thread of one of the two sessions, and the router's end of it.

use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use offhand_core::agents::Seat;
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Platform;
use serde_json::Value;

use crate::mcp::holder::{Holder, other};
use crate::mcp::protocol::{Screen, failure, refuse, write};

/// The platform of a session, and whether the person is shown its desktop:
/// `this_os::watched_from_first_open`, or a test's.
pub type Made = Result<(Box<dyn Platform>, Option<Shown>), Error>;

/// The JSON-RPC 2.0 code of a server that broke down over a request.
const INTERNAL_ERROR: i64 = -32603;

/// What a session does for the router, on its own thread.
type Job<'a> = Box<dyn FnOnce(&mut Holder, Screen<'_>) + Send + 'a>;

/// The router's end of one session.
pub(super) struct Link<'a> {
    pub(super) desktop: Desktop,
    jobs: Sender<Job<'a>>,
    /// How many jobs it was given and did not end.
    queued: Arc<AtomicUsize>,
    /// Whether it let the router wait in vain. It counts until the session
    /// has caught up.
    late: bool,
}

/// The session's end of a `Link`.
pub(super) struct Work<'a> {
    jobs: Receiver<Job<'a>>,
    queued: Arc<AtomicUsize>,
}

impl Work<'_> {
    /// Does what the router asks, until that ends.
    pub(super) fn run(&self, mut holder: Holder, made: Made, seat: Option<Seat>) {
        let mut platform = made.map(|(platform, shown)| {
            holder.shown(shown);
            platform
        });
        // One with no platform acts on nothing and has no part in the list.
        let mut holder = holder.placed(seat.filter(|_| platform.is_ok()));
        for job in &self.jobs {
            let screen: Screen<'_> = match &mut platform {
                Ok(platform) => Ok(platform.as_mut()),
                Err(error) => Err(error),
            };
            job(&mut holder, screen);
            self.queued.fetch_sub(1, SeqCst);
        }
    }
}

impl<'a> Link<'a> {
    pub(super) fn new(desktop: Desktop) -> (Self, Work<'a>) {
        let ((give, jobs), queued) = (channel(), Arc::<AtomicUsize>::default());
        let link = Self {
            desktop,
            jobs: give,
            queued: queued.clone(),
            late: false,
        };
        (link, Work { jobs, queued })
    }

    pub(super) fn idle(&self) -> bool {
        self.queued.load(SeqCst) == 0
    }

    /// Whether it is not to be waited for: it hangs, broke down or is long
    /// at work.
    pub(super) fn silent(&mut self) -> bool {
        self.late &= !self.idle();
        self.late
    }

    /// Gives it `job`. One that broke down drops it.
    pub(super) fn send(&self, job: impl FnOnce(&mut Holder, Screen<'_>) + Send + 'a) {
        self.queued.fetch_add(1, SeqCst);
        _ = self.jobs.send(Box::new(job));
    }

    /// Asks it something, unless it is silent.
    pub(super) fn ask<T: Send + 'a>(
        &mut self,
        ask: impl FnOnce(&mut Holder, Screen<'_>) -> T + Send + 'a,
    ) -> Option<Receiver<T>> {
        if self.silent() {
            return None;
        }
        let (answer, answers) = channel();
        self.send(move |holder, screen| _ = answer.send(ask(holder, screen)));
        Some(answers)
    }

    /// What it answered, if that came before `until`.
    pub(super) fn answer<T>(&mut self, asked: Option<Receiver<T>>, until: Instant) -> Option<T> {
        let left = until.saturating_duration_since(Instant::now());
        let answer = asked?.recv_timeout(left).ok();
        self.late = answer.is_none();
        answer
    }

    /// The error of a call for it while it is silent. Such a call is not
    /// sent: a line that runs long after the caller gave up on it would
    /// surprise everybody.
    pub(super) fn silence(&self) -> Error {
        let there = other(self.desktop);
        Error::new(
            ErrorCode::Io,
            format!(
                "the session on {} does not answer: it is long at work, hangs or broke down. \
                 Nothing of this call was done. The session on {} goes on: observe with \
                 `desktop` `{}`",
                self.desktop.named(),
                there.named(),
                there.as_str()
            ),
        )
    }
}

type Writer<'a> = (&'a mut (dyn Write + Send), io::Result<()>);

/// Where the replies go, each whole, and what became of the latest: after
/// one that failed nothing is written and nothing is done.
pub(super) struct Output<'a>(Mutex<Writer<'a>>);

impl<'a> Output<'a> {
    pub(super) const fn new(output: &'a mut (dyn Write + Send)) -> Self {
        Self(Mutex::new((output, Ok(()))))
    }

    fn lock(&self) -> MutexGuard<'_, Writer<'a>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn write(&self, reply: &Value) {
        let (output, written) = &mut *self.lock();
        if written.is_ok() {
            *written = write(*output, reply);
        }
    }

    pub(super) fn failed(&self) -> bool {
        self.lock().1.is_err()
    }

    /// The error of the reply that could not be written, once all are.
    pub(super) fn ended(&self) -> io::Result<()> {
        std::mem::replace(&mut self.lock().1, Ok(()))
    }
}

/// The reply a request is owed. A session that breaks down over it leaves
/// an error in its place.
pub(super) struct Owed<'a> {
    pub(super) id: Option<Value>,
    pub(super) desktop: Desktop,
    pub(super) output: &'a Output<'a>,
}

impl Owed<'_> {
    pub(super) fn pay(mut self, reply: &Value) {
        self.id = None;
        self.output.write(reply);
    }
}

impl Drop for Owed<'_> {
    fn drop(&mut self) {
        let Some(id) = self.id.take() else {
            return;
        };
        let said = format!(
            "the session on {} broke down, and what this call did there is not known; only \
             restarting the server brings that session back. The one on {} goes on",
            self.desktop.named(),
            other(self.desktop).named()
        );
        let reply = failure(Some(id), refuse(INTERNAL_ERROR, said));
        self.output.write(&reply);
    }
}
