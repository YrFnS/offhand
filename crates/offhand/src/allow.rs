//! `offhand allow`: the person says before they leave that an agent may press
//! Send in one window, and for how long. The yes lives in this process, so it
//! ends with it (see `session::ahead` in core).

use std::io::{self, Write};
use std::thread;
use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::platform::{Ahead, Holds, Platform};
use offhand_core::session::{Over, ask_ahead, hold_ahead};
use serde_json::{Value, json};

use crate::agents::seat;
use crate::args::AllowArgs;
use crate::observe::{COMMAND_LINE, choose};

/// Asks, and holds the yes through `tell` until it is over. `offhand agents`
/// lists it meanwhile, and `offhand stop` ends it as it ends an agent.
pub fn run(
    args: &AllowArgs,
    config: &Config,
    platform: &mut dyn Platform,
    tell: impl FnOnce(&Ahead, Holds) -> Result<(), Error>,
) -> Result<(String, Value), Error> {
    let window = choose(&args.pick, platform.windows()?, &COMMAND_LINE)?;
    let rules = config.risk_rules()?;
    let safety = &config.safety;
    let ahead = ask_ahead(platform, &window, args.minutes, (safety, &rules))?;
    // Before the yes counts: one that nobody could stop does not.
    let seat = seat(config, "allow", Mode::Background, Desktop::Person);
    if let Some(seat) = &seat {
        seat.windows(&[&window]);
        seat.working()?;
    }
    let holds = Holds::default();
    tell(&ahead, holds.clone())?;
    // On standard error: a JSON result is one object, printed at the end. On a
    // thread: a terminal that takes no output must not put off the end.
    let said = format!(
        "Allowed for {} min. Leave this running: closing it ends the yes.",
        args.minutes
    );
    thread::spawn(move || _ = writeln!(io::stderr(), "{said}"));
    let time = Duration::from_secs(u64::from(args.minutes) * 60);
    let (over, why) = match hold_ahead(platform, seat, (&ahead, &holds, time), safety)? {
        Over::Time => ("the time is over", "time"),
        Over::Closed => ("the window closed", "closed"),
    };
    let text = format!("{over}: each Send is asked about again\n");
    Ok((text, json!({ "over": why })))
}
