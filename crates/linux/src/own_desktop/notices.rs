//! The notifications of the agent's own desktop.
//!
//! An app shows a notification by a call to whoever holds the name
//! `org.freedesktop.Notifications` on its session bus, and nobody but that
//! holder can press an action of one: the app takes `ActionInvoked` from it
//! alone. On the desktop of its own offhand has the bus to itself, so it is
//! that holder there. What apps show is kept until it is dismissed, replaced
//! or taken back, and is read and pressed as a window called `Notifications`
//! (`notices_window`), so every rule for a window holds for it.
//!
//! On the person's desktop their own service has the name. There is no call
//! that lists what it shows, and none that presses an action, so offhand
//! leaves those alone.
//!
//! What an app says is data from that app. A picture it sends is dropped, and
//! no program is started for it.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use offhand_core::error::Error;
use zbus::OwnedVariant;
use zbus::message::{Message, Type};

use crate::bus::{Bus, lost};
use crate::local::Door;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// The most that are kept: with more, the oldest is let go.
const MOST: usize = 50;
/// The most characters kept of each text of a notification.
const CHARS: usize = 2_000;
/// The wait for a message before the orders are looked at again.
const LOOK: Duration = Duration::from_millis(50);
/// Why one closed, as the specification numbers it.
const DISMISSED: u32 = 2;
const TAKEN_BACK: u32 = 3;

/// What `Notify` is called with.
type Asked = (
    String,
    u32,
    String,
    String,
    String,
    Vec<String>,
    HashMap<String, OwnedVariant>,
    i32,
);

/// One notification that an app shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub(super) id: u32,
    pub(super) app: String,
    pub(super) title: String,
    pub(super) body: String,
    /// The key of each action, and what its button says.
    pub(super) actions: Vec<(String, String)>,
    /// Whether it stays once an action of it was pressed.
    stays: bool,
}

/// What is done with one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Order {
    Dismiss,
    /// The action with this key.
    Press(String),
}

type Shown = Arc<Mutex<Vec<Notice>>>;

fn lock(shown: &Shown) -> MutexGuard<'_, Vec<Notice>> {
    shown.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The service, which ends when this is dropped.
pub(crate) struct Notices {
    shown: Shown,
    orders: Option<Sender<(u32, Order)>>,
    serves: Option<JoinHandle<()>>,
}

impl Drop for Notices {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(serves) = self.serves.take() {
            _ = serves.join();
        }
    }
}

impl Notices {
    /// Takes the name on the bus at `door`, and answers there from now on.
    pub(super) fn serve(door: &Door, limit: Duration) -> Result<Self, Error> {
        let mut bus = Bus::open(door, limit)?;
        bus.takes_name(NAME)?;
        let shown = Shown::default();
        let (orders, ordered) = channel();
        let mut service = Service {
            bus,
            shown: shown.clone(),
            last: 0,
        };
        let serves = thread::Builder::new()
            .name("offhand notifications".to_owned())
            .spawn(move || _ = service.runs(&ordered))
            .map_err(lost)?;
        Ok(Self {
            shown,
            orders: Some(orders),
            serves: Some(serves),
        })
    }

    /// What is shown now, the newest first.
    pub(super) fn shown(&self) -> Vec<Notice> {
        lock(&self.shown).iter().rev().cloned().collect()
    }

    /// Hands an order over. The notification is gone from `shown` at once,
    /// unless it stays. False where no app shows it any more.
    pub(super) fn order(&self, id: u32, order: Order) -> bool {
        let mut shown = lock(&self.shown);
        let Some(at) = shown.iter().position(|notice| notice.id == id) else {
            return false;
        };
        let stays = shown[at].stays && order != Order::Dismiss;
        let sent = self.orders.as_ref().map(|orders| orders.send((id, order)));
        if sent.is_none_or(|sent| sent.is_err()) {
            return false;
        }
        if !stays {
            shown.remove(at);
        }
        true
    }
}

struct Service {
    bus: Bus,
    shown: Shown,
    /// The id the last new one got.
    last: u32,
}

fn cut(text: String) -> String {
    match text.char_indices().nth(CHARS) {
        Some((end, _)) => text[..end].to_owned(),
        None => text,
    }
}

/// The notification that `Notify` asked for, under `id`.
pub(super) fn notice(id: u32, asked: Asked) -> Notice {
    let (app, _, _, title, body, actions, hints, _) = asked;
    let mut texts = actions.into_iter();
    let mut actions = Vec::new();
    while let (Some(key), Some(label)) = (texts.next(), texts.next()) {
        // The one a click on the whole notification does often has no label.
        let label = if label.trim().is_empty() {
            key.clone()
        } else {
            label
        };
        actions.push((key, cut(label)));
    }
    let stays = hints.get("resident");
    let stays = stays.and_then(|stays| bool::try_from(stays).ok());
    Notice {
        id,
        app: cut(app),
        title: cut(title),
        body: cut(body),
        actions,
        stays: stays.unwrap_or(false),
    }
}

impl Service {
    /// Answers until nobody can give an order any more, or the bus ends.
    fn runs(&mut self, ordered: &Receiver<(u32, Order)>) -> Result<(), Error> {
        loop {
            match ordered.try_recv() {
                Ok((id, order)) => {
                    self.does(id, &order)?;
                    continue;
                }
                Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => {}
            }
            if let Some(call) = self.bus.comes(LOOK)? {
                self.takes(&call)?;
            }
        }
    }

    fn does(&mut self, id: u32, order: &Order) -> Result<(), Error> {
        if let Order::Press(key) = order {
            self.bus.signals(PATH, NAME, "ActionInvoked", &(id, key))?;
        }
        if lock(&self.shown).iter().any(|notice| notice.id == id) {
            return Ok(());
        }
        self.closed(id, DISMISSED)
    }

    fn closed(&mut self, id: u32, why: u32) -> Result<(), Error> {
        self.bus
            .signals(PATH, NAME, "NotificationClosed", &(id, why))
    }

    /// One message: a call is answered, all else is passed over.
    fn takes(&mut self, call: &Message) -> Result<(), Error> {
        if call.message_type() != Type::MethodCall {
            return Ok(());
        }
        let header = call.header();
        let member = header.member().map(ToString::to_string);
        let body = call.body();
        match member.as_deref() {
            Some("GetCapabilities") => {
                let can = ["actions", "body", "persistence"];
                self.bus.returns(call, &&can[..])
            }
            Some("GetServerInformation") => {
                let version = env!("CARGO_PKG_VERSION");
                self.bus
                    .returns(call, &("offhand", "offhand", version, "1.2"))
            }
            Some("Notify") => match body.deserialize::<Asked>() {
                Ok(asked) => {
                    let id = self.shows(asked);
                    self.bus.returns(call, &id)
                }
                Err(_) => self.bus.refuses(call),
            },
            Some("CloseNotification") => match body.deserialize::<u32>() {
                Ok(id) => {
                    self.bus.returns(call, &())?;
                    let mut shown = lock(&self.shown);
                    let before = shown.len();
                    shown.retain(|notice| notice.id != id);
                    let was_there = shown.len() < before;
                    drop(shown);
                    if was_there {
                        self.closed(id, TAKEN_BACK)?;
                    }
                    Ok(())
                }
                Err(_) => self.bus.refuses(call),
            },
            _ => self.bus.refuses(call),
        }
    }

    /// Keeps what an app shows, in the place of the one it replaces, and
    /// gives its id.
    fn shows(&mut self, asked: Asked) -> u32 {
        let replaced = asked.1;
        let mut shown = lock(&self.shown);
        if let Some(old) = shown.iter_mut().find(|notice| notice.id == replaced) {
            *old = notice(replaced, asked);
            return replaced;
        }
        // 0 is no id.
        self.last = self.last.checked_add(1).unwrap_or(1);
        shown.push(notice(self.last, asked));
        if shown.len() > MOST {
            shown.remove(0);
        }
        self.last
    }
}
