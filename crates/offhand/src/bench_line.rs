//! `offhand bench --line`: one line that acts on the window, timed.
//!
//! The line goes the way every line goes: through a session, its safety gate
//! and the list of agents, in background mode, which leaves the person's
//! mouse and keyboard alone. What is timed is that way, from the line to the
//! app's answer, and not the looks for a change that follow a batch.

use offhand_core::actions::{Command, parse_line};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::{Platform, Window};
use offhand_core::session::Session;

use crate::agents::seat;

/// A session on the measured window, and the line it runs each time.
pub struct Acting {
    session: Session,
    batch: [Command; 1],
    /// The number of the snapshot `look` took.
    snapshot: u64,
}

impl Acting {
    /// The line `text`. It names its element: each run reads the window
    /// anew, and a number the caller has from before could be another
    /// element by then.
    pub fn parse(text: &str) -> Result<Command, Error> {
        let line = parse_line(text)?;
        if matches!(line, Command::Named(_)) {
            return Ok(line);
        }
        Err(Error::new(
            ErrorCode::InvalidArgs,
            "--line needs a command that names its element, as in `click \"Save\"`: each run reads \
             the window anew, so a number may be another element by then",
        ))
    }

    pub fn on(line: &Command, window: &Window, config: &Config) -> Result<Self, Error> {
        let mut limits = config.limits.clone();
        limits.change_looks = 0;
        let mode = Mode::Background;
        let mut session =
            Session::unbound(mode, config.risk_rules()?, limits, config.actions.clone())
                .with_confirmation(&config.safety)
                .with_person(&config.drive)
                .with_marks(&config.marks)
                .with_seat(seat(config, "bench", mode, Desktop::Person))
                .on_desktop(Desktop::Person)?;
        session.bind_to(window)?;
        Ok(Self {
            session,
            batch: [line.clone()],
            snapshot: 0,
        })
    }

    /// Reads the window for the next `act`, which is not timed.
    pub fn look(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        (self.snapshot, _) = self.session.observe(platform)?;
        Ok(())
    }

    /// Runs the line. One that is stopped ends the bench with its code.
    pub fn act(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let result = self.session.run(platform, self.snapshot, &self.batch)?;
        result.stopped.map_or(Ok(()), |stop| Err(stop.error))
    }
}
