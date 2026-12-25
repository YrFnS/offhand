//! The names `open` was given on the agent's own desktop, each with the
//! process it started, and what was started there last. An app is seldom
//! listed under the name it is opened by ("Text Editor" runs
//! `gnome-text-editor`), and a caller asks for its window by the name it
//! opened.

use offhand_core::platform::Started;

use super::marked;
use crate::process;

/// One start.
#[derive(Debug, Clone)]
struct Begun {
    /// The name `open` was given, as it compares names.
    name: String,
    /// The name of the program file, until the process says another.
    app: String,
    id: u32,
    /// When the process started: the id alone may be another's by now.
    since: Option<u64>,
    number: usize,
}

/// What was started on one desktop, in its order.
#[derive(Default)]
pub(crate) struct Opened(Vec<Begun>);

/// `name` as `open` compares it: no case and no spaces around it.
fn compared(name: &str) -> String {
    name.trim().to_lowercase()
}

impl Begun {
    /// The name `windows` lists the app under: the program its process runs
    /// now, which a script that started it is not.
    fn app(&self) -> String {
        match process::read(self.id) {
            (since, name) if since == self.since && !name.is_empty() => name,
            _ => self.app.clone(),
        }
    }
}

impl Opened {
    /// The number of the next start, from 1.
    pub(super) const fn next(&self) -> usize {
        self.0.len() + 1
    }

    /// Notes that `open` was asked for `name` and started the program file
    /// `app` as the process `id`.
    pub(super) fn note(&mut self, name: &str, app: &str, id: u32) {
        self.0.push(Begun {
            name: compared(name),
            app: app.to_owned(),
            id,
            since: process::read(id).0,
            number: self.next(),
        });
    }

    /// What `Platform::started` answers, on the desktop `mark`. Two names
    /// that started the same app find none: a window of it may be the
    /// other's.
    pub(super) fn started(&self, name: Option<&str>, mark: &str) -> Option<Started> {
        let latest = self.0.last()?;
        let begun = match name.map(compared) {
            None => latest,
            Some(name) => {
                let begun = self.0.iter().rfind(|begun| begun.name == name)?;
                let others = self.0.iter().filter(|other| other.name != name);
                let app = compared(&begun.app());
                if others
                    .into_iter()
                    .any(|other| compared(&other.app()) == app)
                {
                    return None;
                }
                begun
            }
        };
        Some(Started {
            app: begun.app(),
            alone: self.0.len() == 1,
            ended: begun.number == latest.number && marked::of(mark, Some(begun.number)).is_empty(),
        })
    }
}
