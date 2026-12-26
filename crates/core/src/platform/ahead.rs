//! A yes the person gave before anything asked: see `session::ahead`.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::made_by::MadeBy;
use super::window::WindowHandle;

/// One window in which a button that sends may be pressed unasked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ahead {
    pub window: WindowHandle,
    /// Who made that window. Another one may get its handle.
    pub by: MadeBy,
    /// The scheme and the host of its page. None where no page is.
    pub site: Option<String>,
}

/// Whether a yes holds right now. Who watches for its end renews it again and
/// again, so it is over also when that one hangs, as on a terminal that takes
/// no more output. It starts as over.
#[derive(Debug, Clone, Default)]
pub struct Holds(Arc<Mutex<Option<Instant>>>);

impl Holds {
    pub fn renew(&self, time: Duration) {
        self.set(Some(Instant::now() + time));
    }

    pub fn end(&self) {
        self.set(None);
    }

    pub fn now(&self) -> bool {
        let until = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        until.is_some_and(|until| Instant::now() < until)
    }

    fn set(&self, until: Option<Instant>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = until;
    }
}

impl Ahead {
    /// As the process that holds it says it to the ones that ask. None of a
    /// window whose process the OS does not name: nothing would tell it from
    /// a later one.
    pub fn told(&self) -> Option<String> {
        let MadeBy::Process { id, started } = self.by else {
            return None;
        };
        let site = self.site.as_ref();
        let site = site.map_or_else(|| "none".to_owned(), |site| format!("page {site}"));
        Some(format!("{id} {started} {site}\n"))
    }

    /// What `told` said of `window`. None of anything else, one cut short too.
    pub fn read(window: WindowHandle, told: &str) -> Option<Self> {
        let mut parts = told.strip_suffix('\n')?.splitn(3, ' ');
        let (id, started, site) = (parts.next()?, parts.next()?, parts.next()?);
        let site = match site.strip_prefix("page ") {
            Some(site) => Some(site.to_owned()),
            None if site == "none" => None,
            None => return None,
        };
        let by = MadeBy::Process {
            id: id.parse().ok()?,
            started: started.parse().ok()?,
        };
        Some(Self { window, by, site })
    }
}
