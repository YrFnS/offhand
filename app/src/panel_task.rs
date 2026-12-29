//! The task the window starts for its person: Start, Stop, and what the
//! window says of it. Nothing here starts a task but a press on Start.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;

use slint::{ComponentHandle, Global};

use super::{Panel, reason};
use crate::offhand::Offhand;
use crate::run::{End, Halt, Run};
use crate::ui::{PanelWindow, TaskState, Words};

impl Panel {
    /// Start was pressed. It starts nothing without a task, and nothing
    /// while the task it started before still runs.
    pub(super) fn start_task(self: &Arc<Self>, task: &str, mode: &str, app: &str) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let task = task.trim();
        let mut calls = self.calls();
        if task.is_empty() || calls.task.is_some() {
            return;
        }
        let words = Words::get(&window);
        // Started on this thread, so that a Stop pressed next finds its
        // program: no task is ever on its way to a start.
        let run = match Run::start(&self.offhand, mode, app.trim(), task) {
            Ok(run) => Arc::new(run),
            Err(failure) => {
                let why = reason(&words, failure);
                return window.set_task_said(words.invoke_task_not_started(why));
            }
        };
        calls.task = Some(run.clone());
        // Who starts a task is not on the way out.
        calls.leaving = false;
        drop(calls);
        window.set_task_state(TaskState::Running);
        window.set_task_said(words.get_task_running());
        let ended = run.clone();
        self.start(
            move |_: &Offhand| run.end(),
            move |panel, window, end| panel.task_ended(window, &ended, end),
        );
    }

    /// Whether `run` is the task the window has now.
    fn has(&self, run: &Arc<Run>) -> bool {
        let calls = self.calls();
        calls
            .task
            .as_ref()
            .is_some_and(|task| Arc::ptr_eq(task, run))
    }

    /// The program of `run` has ended.
    pub(super) fn task_ended(self: &Arc<Self>, window: &PanelWindow, run: &Arc<Run>, end: End) {
        if !self.has(run) {
            return;
        }
        let mut calls = self.calls();
        calls.task = None;
        let leaving = calls.leaving;
        drop(calls);
        // An end that is not a good one is told in sight, also behind the
        // icon. Not the one a program waits for that was asked to end.
        if !leaving && end.code != "0" && !window.window().is_visible() {
            self.show();
        }
        let words = Words::get(window);
        window.set_task_state(TaskState::Idle);
        window.set_task_said(if run.ended_here() {
            // What still works shows in the list at once, with its own Stop.
            let mut calls = self.calls();
            calls.outdated = calls.listing;
            drop(calls);
            self.refresh();
            words.get_task_ended_here()
        } else {
            words.invoke_task_ended(end.code.into(), end.said.into())
        });
        self.leave(window);
    }

    /// Stop all has answered. It stops what is in the list, which a task of
    /// this window may not be: one that still runs says so, and what stops
    /// it.
    pub(super) fn outlived_stop_all(&self, window: &PanelWindow) {
        let task = self.calls().task.clone();
        // Not over what its own Stop, which is under way, will say.
        if task.is_some_and(|run| !run.stopping.load(SeqCst)) {
            window.set_task_said(Words::get(window).get_task_after_stop_all());
        }
    }

    /// Stop was pressed, or the program was asked to end. One Stop of a task
    /// runs at a time.
    pub(super) fn stop_task(self: &Arc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let Some(run) = self.calls().task.clone() else {
            return;
        };
        if run.stopping.swap(true, SeqCst) {
            return;
        }
        window.set_task_state(TaskState::Stopping);
        window.set_task_said(Words::get(&window).get_task_stopping());
        let halted = run.clone();
        let stop = self.start(
            move |offhand: &Offhand| run.halt(offhand),
            move |panel, window, halt| panel.task_halted(window, &halted, halt),
        );
        // Carried out also when the window closes first.
        self.calls().stops.push(stop);
    }

    /// Says what a Stop of `run` did. A Stop that failed is said as one,
    /// and Stop is offered again.
    pub(super) fn task_halted(self: &Arc<Self>, window: &PanelWindow, run: &Arc<Run>, halt: Halt) {
        run.stopping.store(false, SeqCst);
        // One that ended meanwhile has said how.
        if !self.has(run) {
            return;
        }
        let words = Words::get(window);
        let (stopped, said) = match halt {
            Halt::Stopped => (true, words.get_task_stopped()),
            Halt::Ended => (true, words.get_task_ended_here()),
            Halt::Over => (true, words.get_task_over()),
            Halt::Gone => (false, words.get_task_gone()),
            Halt::LeftRunning => (false, words.get_task_left_running()),
            Halt::Unread => (false, words.get_task_unread()),
            Halt::Unsure(warning) => (false, words.invoke_task_unsure(warning.into())),
            Halt::NotEnded(why) => (false, words.invoke_task_not_ended(why.into())),
            Halt::InDoubt(failure) => {
                let why = reason(&words, failure);
                (false, words.invoke_task_in_doubt(why))
            }
            Halt::Failed(failure) => {
                let why = reason(&words, failure);
                (false, words.invoke_task_not_stopped(why))
            }
        };
        // The program does not end with a task that was not stopped, and the
        // window says so in sight, also when it was closed behind the icon.
        // With one that was stopped it ends as the task's program does.
        if !stopped {
            self.tell();
        }
        // Until its program has ended, it can be stopped again.
        window.set_task_state(TaskState::Running);
        window.set_task_said(said);
    }
}
