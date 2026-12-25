//! What a run tells as it goes: each step and each new task, in print and in
//! its records.

use std::io::Write;

use offhand_core::brain::Step;
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;

use super::timing_file::TimingFile;
use super::{json_lines, print};

/// Where a run is told, and what was told of it so far.
pub(super) struct Told<'a, 'o> {
    pub out: Option<&'a mut (dyn Write + 'o)>,
    /// Whether it prints lines of JSON in place of the text.
    pub json_lines: bool,
    pub mode: Mode,
    pub log: Option<TimingFile>,
    pub steps: Vec<Step>,
    /// See `Outcome::new_tasks`.
    pub new_tasks: Vec<(usize, String)>,
}

impl Told<'_, '_> {
    /// The run of `task` begins. `listens` says whether the person can type.
    pub fn start(&mut self, desktop: Desktop, aside: Option<&str>, task: &str, listens: bool) {
        let mode = self.mode;
        let text = if self.json_lines {
            json_lines::start(mode, desktop, task)
        } else {
            let hint = if listens { print::MAY_TYPE } else { "" };
            print::head(mode, desktop, aside, task) + hint
        };
        self.show(&text);
    }

    pub fn step(&mut self, step: Step) {
        let number = self.steps.len() + 1;
        let text = if self.json_lines {
            json_lines::step(number, &step)
        } else {
            print::step_text(self.mode, number, &step)
        };
        self.show(&text);
        if let Some(log) = &mut self.log {
            log.step(number, &step);
        }
        self.steps.push(step);
    }

    /// The person gave `task` in the place of the one before.
    pub fn new_task(&mut self, task: &str) {
        let text = if self.json_lines {
            json_lines::new_task(task)
        } else {
            print::new_task(task)
        };
        self.show(&text);
        self.new_tasks.push((self.steps.len(), task.to_owned()));
    }

    /// Prints `text` and flushes it, so a person watching sees it now. A
    /// write that fails is let go: the run is not stopped for it.
    fn show(&mut self, text: &str) {
        if let Some(out) = self.out.as_deref_mut() {
            _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
        }
    }
}
