//! What the window shows and what its buttons do. Every call to offhand runs
//! on a thread of its own and hands its answer back to the window's thread.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use slint::{ComponentHandle, Global, Model, ModelRc, PlatformError, Timer, TimerMode, VecModel};

use crate::agents::{Agent, Desktop, State, plain};
use crate::offhand::{Failure, Offhand, Stop};
use crate::run::Run;
use crate::ui::{AgentDesktop, AgentRow, AgentState, PanelWindow, View, Words};

#[path = "panel_task.rs"]
mod task;
#[path = "panel_tray.rs"]
mod tray;

/// How often the list is read while the window is in sight.
const EVERY: Duration = Duration::from_secs(1);

/// Characters shown of the name of an app, a window or a client.
const LONGEST_NAME: usize = 200;

/// Characters shown of why there is no list: a long path and what is wrong
/// with it. The place where the list would be does not scroll.
const LONGEST_TROUBLE: usize = 600;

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
    /// The number and the `Agent::id` each had when its Stop was pressed.
    stopping: HashSet<(String, String)>,
    stops: Vec<JoinHandle<()>>,
    /// The task this window started, until the window has seen its end.
    task: Option<Arc<Run>>,
    /// The person asked the program to end while that task ran: it ends once
    /// the task is stopped.
    leaving: bool,
    /// Ends the program, where an icon in the notification area keeps it
    /// behind its closed window. None: closing the window ends it.
    tray: Option<Box<dyn Fn() + Send>>,
}

/// Opens the window and returns when the person has ended the program.
pub fn run(offhand: Offhand) -> Result<(), PlatformError> {
    let window = PanelWindow::new()?;
    let panel = open(&window, offhand);
    // Without an icon the window does all there is, as where there is none.
    #[cfg(windows)]
    let _tray = tray::make(&panel).ok();
    stay(&window, &panel)
}

fn stay(window: &PanelWindow, panel: &Arc<Panel>) -> Result<(), PlatformError> {
    panel.refresh();
    let ticking = panel.clone();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, EVERY, move || {
        let unseen = ticking
            .window
            .upgrade()
            .is_none_or(|window| window.window().is_minimized() || !window.window().is_visible());
        if !unseen {
            ticking.refresh();
        }
    });
    loop {
        // Until nothing of the program is in sight: no window and no icon.
        window.run()?;
        let mut calls = panel.calls();
        // With a task, that is the window closed behind an icon that was
        // never there. The task is stopped first then, in the window.
        if calls.task.is_none() || calls.tray.take().is_none() {
            break;
        }
        drop(calls);
        panel.quit();
    }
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
    window.on_is_task(|text| !text.trim().is_empty());
    let starting = panel.clone();
    window.on_start_task(move |task, mode, app| starting.start_task(&task, &mode, &app));
    let stopping = panel.clone();
    window.on_stop_task(move || stopping.stop_task());
    let closing = panel.clone();
    window
        .window()
        .on_close_requested(move || closing.closing());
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
                update(window, &agents, |agent| {
                    let mut row = row(agent, now);
                    let mut stopping = calls.stopping.iter();
                    if calls.stopping_all || stopping.any(|(number, id)| agent.is(number, id)) {
                        row.state = AgentState::Stopping;
                    }
                    row
                });
                window.set_view(View::Agents);
            }
            // The rows stay behind the reason, in the order they have.
            Err(failure) => {
                window.set_trouble(failure.trouble);
                window.set_trouble_detail(plain(&failure.detail, LONGEST_TROUBLE).into());
                window.set_view(View::Failed);
            }
        }
    }

    fn stop(self: &Arc<Self>, row: AgentRow) {
        let mut calls = self.calls();
        let pressed = (row.number.to_string(), row.id.to_string());
        if !calls.stopping.insert(pressed.clone()) {
            return;
        }
        self.show_stopping(|other| other.id == row.id);
        let (number, id) = pressed.clone();
        let stop = self.start(
            move |offhand| offhand.stop(&number, &id),
            move |panel, window, answer| {
                panel.calls().stopping.remove(&pressed);
                // What did not stop is told in sight, also behind the icon.
                if !matches!(answer, Ok(Stop::Stopped | Stop::Ended | Stop::Another)) {
                    panel.show();
                }
                let words = Words::get(window);
                let number = row.number;
                panel.stopped(
                    window,
                    match answer {
                        Ok(Stop::Stopped) => words.invoke_stopped(number),
                        Ok(Stop::LeftRunning) => words.invoke_left_running(number),
                        Ok(Stop::Ended) => words.invoke_ended(number),
                        Ok(Stop::Another) => words.invoke_another(number),
                        Ok(Stop::InDoubt(failure)) => {
                            words.invoke_in_doubt(number, reason(&words, failure))
                        }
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
        let stop = self.start(Offhand::stop_all, Self::all_stopped);
        calls.stops.push(stop);
    }

    /// Says what a Stop all did: in sight, also behind the icon, when it
    /// did not stop them all or that is not known.
    fn all_stopped(self: &Arc<Self>, window: &PanelWindow, answer: Result<usize, Failure>) {
        self.calls().stopping_all = false;
        if answer.is_err() {
            self.show();
        }
        let words = Words::get(window);
        self.stopped(
            window,
            match answer {
                Ok(agents) => words.invoke_all_stopped(i32::try_from(agents).unwrap_or(i32::MAX)),
                Err(failure) if failure.leaves_doubt() => {
                    words.invoke_all_in_doubt(reason(&words, failure))
                }
                Err(failure) => words.invoke_all_failed(reason(&words, failure)),
            },
        );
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
    let name = |said: &str| plain(said, LONGEST_NAME);
    let windows: Vec<_> = agent.window.iter().chain(&agent.other_windows).collect();
    let (app, title) = match *windows {
        [] => Default::default(),
        [one] => (name(&one.app), name(&one.title)),
        // Two titles do not fit in a line.
        _ => {
            let apps: Vec<_> = windows.iter().map(|window| name(&window.app)).collect();
            (apps.join(", "), String::new())
        }
    };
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
        desktop: match agent.desktop {
            // Of an agent that cannot be read no desktop is shown.
            Some(Desktop::Person) | None => AgentDesktop::Person,
            Some(Desktop::Own) => AgentDesktop::Own,
            Some(Desktop::Both) => AgentDesktop::Both,
        },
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

/// Makes the window list `agents`, each as `row` says. An agent keeps its
/// line, and the keyboard focus on it, for as long as it is there. A new one
/// comes last, so here only a line that goes away moves others: then the
/// window takes no click on them for a moment.
fn update(window: &PanelWindow, agents: &[Agent], row: impl Fn(&Agent) -> AgentRow) {
    let shown = window.get_agents();
    let model = shown
        .as_any()
        .downcast_ref::<VecModel<AgentRow>>()
        .expect("`open` gave the window this model");
    let is = |agent: &Agent, row: &AgentRow| agent.is(&row.number, &row.id);
    for index in (0..model.row_count()).rev() {
        let old = model.row_data(index);
        if !agents
            .iter()
            .any(|agent| old.as_ref().is_some_and(|old| is(agent, old)))
        {
            model.remove(index);
            window.invoke_rows_moved();
        }
    }
    for agent in agents {
        let row = row(agent);
        let old = model.iter().enumerate().find(|(_, old)| is(agent, old));
        let Some((index, old)) = old else {
            model.push(row);
            continue;
        };
        if row != old {
            model.set_row_data(index, row);
        }
    }
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
