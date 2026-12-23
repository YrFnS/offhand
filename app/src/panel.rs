//! What the window shows and what its buttons do. Every call to offhand runs
//! on a thread of its own and hands its answer back to the window's thread.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use slint::{ComponentHandle, Global, Model, ModelRc, PlatformError, Timer, TimerMode, VecModel};

use crate::agents::{Agent, Desktop, State, plain};
use crate::offhand::{Failure, Offhand, Stop};
use crate::ui::{AgentRow, AgentState, PanelWindow, View, Words};

/// How often the list is read while the window is not minimised.
const EVERY: Duration = Duration::from_secs(1);

/// Characters shown of the name of an app, a window or a client.
const LONGEST_NAME: usize = 200;

struct Panel {
    window: slint::Weak<PanelWindow>,
    offhand: Offhand,
    calls: Mutex<Calls>,
}

/// The calls that run now. There is at most one that lists, one that stops
/// all, and one for each agent being stopped.
#[derive(Default)]
struct Calls {
    listing: bool,
    /// A Stop ended while the list was being read, so that list is old.
    outdated: bool,
    stopping_all: bool,
    /// By `Agent::id`.
    stopping: HashSet<String>,
    stops: Vec<JoinHandle<()>>,
}

/// Opens the window and returns when the person has closed it.
pub fn run(offhand: Offhand) -> Result<(), PlatformError> {
    let window = PanelWindow::new()?;
    let panel = open(&window, offhand);
    panel.refresh();
    let ticking = panel.clone();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, EVERY, move || {
        let minimised = ticking
            .window
            .upgrade()
            .is_none_or(|window| window.window().is_minimized());
        if !minimised {
            ticking.refresh();
        }
    });
    window.run()?;
    // A Stop pressed just before the window was closed is still carried out.
    let stops = std::mem::take(&mut panel.calls().stops);
    for stop in stops {
        // A thread that panicked has nothing left to wait for.
        _ = stop.join();
    }
    Ok(())
}

/// Connects the window's buttons to offhand.
fn open(window: &PanelWindow, offhand: Offhand) -> Arc<Panel> {
    window.set_version(env!("CARGO_PKG_VERSION").into());
    window.set_agents(ModelRc::new(VecModel::<AgentRow>::default()));
    let panel = Arc::new(Panel {
        window: window.as_weak(),
        offhand,
        calls: Mutex::default(),
    });
    let stopping = panel.clone();
    window.on_stop(move |row| stopping.stop(row));
    let stopping = panel.clone();
    window.on_stop_all(move || stopping.stop_all());
    panel
}

impl Panel {
    fn calls(&self) -> MutexGuard<'_, Calls> {
        self.calls
            .lock()
            .expect("nothing panics while it holds the lock")
    }

    /// Runs `call` on a thread of its own, then `then` with its answer on
    /// the window's thread.
    fn start<T: Send + 'static>(
        self: &Arc<Self>,
        call: impl FnOnce(&Offhand) -> T + Send + 'static,
        then: impl FnOnce(&Arc<Self>, &PanelWindow, T) + Send + 'static,
    ) -> JoinHandle<()> {
        let panel = self.clone();
        thread::spawn(move || {
            let answer = call(&panel.offhand);
            let window = panel.window.clone();
            // Fails only once the window is closed: nobody to tell.
            _ = window.upgrade_in_event_loop(move |window| then(&panel, &window, answer));
        })
    }

    /// Reads the list, unless it is being read.
    fn refresh(self: &Arc<Self>) {
        if !std::mem::replace(&mut self.calls().listing, true) {
            self.start(Offhand::agents, Self::listed);
        }
    }

    fn listed(self: &Arc<Self>, window: &PanelWindow, answer: Result<Vec<Agent>, Failure>) {
        let mut calls = self.calls();
        calls.listing = false;
        if std::mem::take(&mut calls.outdated) {
            drop(calls);
            return self.refresh();
        }
        match answer {
            Ok(agents) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs());
                let rows = agents.iter().map(|agent| {
                    let mut row = row(agent, now);
                    if calls.stopping_all || calls.stopping.contains(row.id.as_str()) {
                        row.state = AgentState::Stopping;
                    }
                    row
                });
                update(&window.get_agents(), rows.collect());
                window.set_view(View::Agents);
            }
            Err(failure) => {
                update(&window.get_agents(), Vec::new());
                window.set_trouble(failure.trouble);
                window.set_trouble_detail(failure.detail.into());
                window.set_view(View::Failed);
            }
        }
    }

    fn stop(self: &Arc<Self>, row: AgentRow) {
        let mut calls = self.calls();
        if !calls.stopping.insert(row.id.to_string()) {
            return;
        }
        self.show_stopping(|other| other.id == row.id);
        let (number, id) = (row.number.to_string(), row.id.to_string());
        let stop = self.start(
            move |offhand| offhand.stop(&number, &id),
            move |panel, window, answer| {
                panel.calls().stopping.remove(row.id.as_str());
                let words = Words::get(window);
                let number = row.number;
                panel.stopped(
                    window,
                    match answer {
                        Ok(Stop::Stopped) => words.invoke_stopped(number),
                        Ok(Stop::LeftRunning) => words.invoke_left_running(number),
                        Ok(Stop::Ended) => words.invoke_ended(number),
                        Ok(Stop::Another) => words.invoke_another(number),
                        Err(failure) => words.invoke_not_stopped(number, reason(&words, failure)),
                    },
                );
            },
        );
        calls.stops.retain(|other| !other.is_finished());
        calls.stops.push(stop);
    }

    fn stop_all(self: &Arc<Self>) {
        let mut calls = self.calls();
        if std::mem::replace(&mut calls.stopping_all, true) {
            return;
        }
        self.show_stopping(|_| true);
        let stop = self.start(Offhand::stop_all, |panel, window, answer| {
            panel.calls().stopping_all = false;
            let words = Words::get(window);
            panel.stopped(
                window,
                match answer {
                    Ok(agents) => {
                        words.invoke_all_stopped(i32::try_from(agents).unwrap_or(i32::MAX))
                    }
                    Err(failure) => words.invoke_all_not_stopped(reason(&words, failure)),
                },
            );
        });
        calls.stops.push(stop);
    }

    /// Says what a Stop did, and reads the list as it is after it.
    fn stopped(self: &Arc<Self>, window: &PanelWindow, notice: slint::SharedString) {
        window.set_notice(notice);
        let mut calls = self.calls();
        calls.outdated = calls.listing;
        drop(calls);
        self.refresh();
    }

    /// Shows the agents `which` picks as stopping until the list says more.
    fn show_stopping(&self, which: impl Fn(&AgentRow) -> bool) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let agents = window.get_agents();
        for (index, mut row) in agents.iter().enumerate() {
            if which(&row) && row.state != AgentState::Stopped {
                row.state = AgentState::Stopping;
                agents.set_row_data(index, row);
            }
        }
    }
}

fn reason(words: &Words, failure: Failure) -> slint::SharedString {
    words.invoke_reason(failure.trouble, failure.detail.into())
}

fn row(agent: &Agent, now: u64) -> AgentRow {
    let (app, title) = agent
        .window
        .as_ref()
        .map_or_else(Default::default, |window| {
            (
                plain(&window.app, LONGEST_NAME),
                plain(&window.title, LONGEST_NAME),
            )
        });
    let seconds = now.saturating_sub(agent.started.unwrap_or(now));
    // Whole minutes after the first, so that the row changes only when what
    // it shows does.
    let seconds = if seconds < 60 {
        seconds
    } else {
        seconds - seconds % 60
    };
    AgentRow {
        id: agent.id().into(),
        number: agent.number.to_string().into(),
        known: agent.state.is_some(),
        client: plain(agent.client.as_deref().unwrap_or_default(), LONGEST_NAME).into(),
        app: app.into(),
        title: title.into(),
        own_desktop: agent.desktop == Some(Desktop::Own),
        state: match agent.state {
            None => AgentState::Unknown,
            Some(State::Ready) => AgentState::Ready,
            Some(State::Working) => AgentState::Working,
            Some(State::Paused) => AgentState::Paused,
            Some(State::Stopped) => AgentState::Stopped,
        },
        seconds: i32::try_from(seconds).unwrap_or(i32::MAX),
    }
}

/// Makes `shown` say `rows`. An agent keeps its line on the screen, so that
/// the keyboard focus and a half-made click stay with the agent they were
/// on when another one comes or goes. Both lists are in one order, that of
/// `Offhand::agents`, with no agent twice.
fn update(shown: &ModelRc<AgentRow>, rows: Vec<AgentRow>) {
    let model = shown
        .as_any()
        .downcast_ref::<VecModel<AgentRow>>()
        .expect("`open` gave the window this model");
    for index in (0..model.row_count()).rev() {
        let old = model.row_data(index);
        if !rows
            .iter()
            .any(|row| old.as_ref().is_some_and(|old| old.id == row.id))
        {
            model.remove(index);
        }
    }
    for (index, row) in rows.into_iter().enumerate() {
        match model.row_data(index) {
            Some(old) if old == row => {}
            Some(old) if old.id == row.id => model.set_row_data(index, row),
            _ => model.insert(index, row),
        }
    }
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
