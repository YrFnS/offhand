//! offhand's own loop: look at the window, ask a model, run the lines it
//! answers with, look again.
//!
//! The loop is `task`, and what it tells of a run is in `step`. It knows no platform and no model: it is lent a
//! session, which is the one path to the safety gate and the platform that
//! `offhand mcp` uses too, and a `Model`, which is shown a `Turn` and
//! answers with text (`again` asks it, and asks once more when its service
//! failed for a moment). `look` reads the window for it through the session,
//! `pictured` adds a picture of one that has little to read,
//! `changing` tells a clock in it from a change that matters,
//! `plain` answers in the place of the model a task that is one plain step,
//! `reply` reads that text, `arriving` a line at a time while it is written, `past` lists the lines of the model's earlier
//! replies for each turn and `noted` what it wrote down in them for
//! itself, `words` holds what the model
//! is told (offhand's rules, then the person's notes from the config
//! file), `timing` how long each part of a step took and what its replies cost in tokens, and `ends`
//! what ends a run whatever the model wants, and `script` is the model that reads its replies from a text,
//! for demos and tests.
//!
//! What the model writes and what the screen shows are untrusted text. Of
//! the session the loop calls what reads the window, what runs a batch,
//! and, while the session has no window, what gives it one: nothing a
//! reply holds reaches the mode, the desktop, a setting, a limit, the
//! window the session has, a question to the person, a stop or a pause.

mod again;
mod arriving;
mod changing;
mod ends;
mod given;
mod look;
mod model;
mod noted;
mod past;
mod pictured;
mod plain;
mod reply;
mod script;
mod step;
mod task;
mod timing;
mod words;

pub use given::Task;
pub use model::{Model, ModelError, STOP_LOOK, Turn};
pub use plain::is_plain;
pub use script::Scripted;
pub use step::{Check, End, Step, Took};
pub use task::run;
pub use timing::{Ended, Timing, Tokens};

#[cfg(test)]
mod again_tests;
#[cfg(test)]
mod arriving_tests;
#[cfg(test)]
mod bounds_tests;
#[cfg(test)]
mod changing_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod format_tests;
#[cfg(test)]
mod guard_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod noted_guard_tests;
#[cfg(test)]
mod noted_tests;
#[cfg(test)]
mod notes_tests;
#[cfg(test)]
mod past_tests;
#[cfg(test)]
mod pictured_tests;
#[cfg(test)]
mod plain_tests;
#[cfg(test)]
mod repeat_tests;
#[cfg(test)]
mod reply_tests;
#[cfg(test)]
mod script_tests;
#[cfg(test)]
mod task_tests;
#[cfg(test)]
mod timing_tests;
#[cfg(test)]
mod typed_tests;
#[cfg(test)]
mod words_tests;
