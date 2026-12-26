//! A yes to one button that sends, for some minutes and not only once.
//!
//! A task that talks to somebody presses the same Send again and again, and
//! a question for each has the person sit there and answer. So after their
//! second yes to a click on one such button they are asked once whether it
//! may be pressed unasked for `safety.send_minutes`. A task that sends once
//! puts one question, as before. They answer in the same dialog of the OS as
//! every question, which no caller of offhand can press.
//!
//! What it covers is narrow:
//!
//! - one plain click on a button whose name has the risk word `send` and no
//!   other. Paying, deleting, publishing and every other risk ask each time;
//! - the button they were shown: the same role and the same whole name, in
//!   the same window, and in a web page on the same site. A page whose address
//!   cannot be read is asked about each time;
//! - this session, until the time is over. It is kept in memory alone: a
//!   file could be written by the agent it is about.
//!
//! offhand cannot see what is sent, or to whom. The question says so.

use std::time::{Duration, Instant};

use super::ask::Asking;
use super::fresh::Spot;
use super::point::Frame;
use crate::actions::{self, Command, Target};
use crate::perception::{Element, Role, Snapshot};
use crate::platform::{Answer, Platform, WindowHandle};
use crate::safety::RiskRules;
use crate::text::{quote_shown, shorten, visible};

/// The risk word, as a reason names it, that a yes may last for.
const SEND: &str = "send";

/// What a button says that sends a message and nothing else, whole: "Send
/// payment" is none of them. No setting adds to it, since an agent may be able
/// to edit the config file.
const NAMES: [&str; 8] = [
    "send",
    "send message",
    "send now",
    "send prompt",
    "إرسال",
    "أرسل",
    "إرسال رسالة",
    "إرسال الرسالة",
];

/// One button, as the person was shown it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Button {
    pub window: WindowHandle,
    role: Role,
    name: String,
    /// The scheme and the host of the page that draws it. None where no page
    /// does.
    pub site: Option<String>,
}

/// What the person said of one button.
#[derive(Debug)]
pub(super) struct Said {
    button: Button,
    lasts: Lasts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lasts {
    /// They said yes to one press, and were not asked for more yet.
    Once,
    /// It is pressed unasked until then.
    Until(Instant),
    /// They said no to that, or nothing, and are not asked it again in this
    /// session.
    No,
}

/// The scheme and the host of `address`. None for a page that gives none:
/// nothing would tell it from another.
pub(super) fn site(address: &str) -> Option<String> {
    let (scheme, rest) = address.split_once(':')?;
    // A file is a site of its own.
    if scheme == "file" {
        return address.split(['?', '#']).next().map(str::to_owned);
    }
    let host = rest.strip_prefix("//");
    let host = host.and_then(|rest| rest.split(['/', '?', '#']).next());
    // Of a page with no host, as `about:blank`, nothing tells one from another.
    let host = host.filter(|host| !host.is_empty())?;
    Some(format!("{scheme}://{host}"))
}

/// Whether a document, as a page is, has the element `id` in it.
pub(super) fn in_a_document(snapshot: &Snapshot, id: u32) -> bool {
    let all = snapshot.elements();
    let Some(at) = all.iter().position(|one| one.id == id) else {
        return true;
    };
    let mut depth = all[at].depth;
    all[..at].iter().rev().any(|above| {
        let holds = above.depth < depth;
        depth = depth.min(above.depth);
        holds && above.role == Role::Document
    })
}

/// Whether a button of this name sends, and nothing else.
pub(super) fn sends(name: &str, rules: &RiskRules) -> bool {
    rules.only_risk(name, SEND) && RiskRules::is_one_of(name, &NAMES)
}

/// The button that `command` presses, when a yes to it may last.
pub(super) fn button(
    platform: &mut dyn Platform,
    frame: Frame,
    command: &Command,
    (element, spot): (Option<&Element>, Option<&Spot>),
    (snapshot, rules): (Option<&Snapshot>, &RiskRules),
) -> Option<Button> {
    let Command::Click {
        target: Target::Element(_),
        button: actions::Button::Left,
        double: false,
        modifiers,
    } = command
    else {
        return None;
    };
    let element = element.filter(|_| modifiers.is_empty())?;
    if element.role != Role::Button || !sends(&element.name, rules) {
        return None;
    }
    // One in a dialog of the window is not in the window they said yes to,
    // and of two that read the same nothing tells which one they meant.
    let spot = spot.filter(|spot| spot.window.is_none())?;
    let snapshot = snapshot?;
    let same = |one: &&Element| one.role == element.role && one.name == element.name;
    if snapshot.elements().iter().filter(same).count() != 1 {
        return None;
    }
    let window = frame.window?;
    // One that cannot be told from another page's is asked about each time.
    let site = match platform.page(window, spot.handle).ok()? {
        Some(address) => Some(site(&address)?),
        // Not every platform reads the address of every browser's page.
        None if in_a_document(snapshot, element.id) => return None,
        None => None,
    };
    Some(Button {
        window,
        role: element.role,
        name: element.name.clone(),
        site,
    })
}

impl Asking {
    /// Whether the person's yes to `button` still lasts at `now`.
    pub fn lasts(&self, button: &Button, now: Instant) -> bool {
        matches!(self.said_of(button), Some(Lasts::Until(until)) if now < until)
    }

    /// Every yes so far is over.
    pub fn forget(&self) {
        self.said.borrow_mut().clear();
    }

    /// The same of every yes in these windows. Another window may be given
    /// the handle of one that closed.
    pub fn over(&self, closed: &[WindowHandle]) {
        let mut said = self.said.borrow_mut();
        said.retain(|said| !closed.contains(&said.button.window));
    }

    fn said_of(&self, button: &Button) -> Option<Lasts> {
        let said = self.said.borrow();
        let said = said.iter().find(|said| said.button == *button);
        said.map(|said| said.lasts)
    }

    /// The person just said yes to one press of `button`. From the second yes
    /// on they are asked, once, whether it may be pressed unasked for some
    /// time. Whatever comes of it, the yes they gave stands for the line it
    /// was for. A run whose questions are counted keeps them for its lines.
    pub fn offer(&self, platform: &mut dyn Platform, button: Button) {
        if self.lasting.is_zero() || self.most != usize::MAX {
            return;
        }
        let lasts = match self.said_of(&button) {
            Some(Lasts::No) => return,
            None => Lasts::Once,
            Some(Lasts::Once | Lasts::Until(_)) => {
                match self.put(platform, &self.offers(&button)) {
                    Ok(Answer::Yes) => Lasts::Until(Instant::now() + self.lasting),
                    Ok(Answer::No | Answer::TimedOut) | Err(_) => Lasts::No,
                }
            }
        };
        let mut said = self.said.borrow_mut();
        said.retain(|said| said.button != button);
        said.push(Said { button, lasts });
    }

    /// offhand's own words come first, as in every question.
    fn offers(&self, button: &Button) -> String {
        let seconds = self.wait.as_millis().div_ceil(1000);
        let minutes = for_minutes(self.lasting.as_secs() / 60);
        let mut words = format!(
            "You allowed this press of the button below. May the AI agent press it again for the \
             next {minutes} without asking you?\n\
             No answer within {seconds} s means no, and you are then asked each time.\n\n\
             offhand cannot see what is sent, or to whom. Say no in a window that can send \
             money. It counts for every button of this name in this window, until the agent's \
             session ends. Paying and deleting still ask each time.\n\n\
             Element: {} {}",
            button.role.word(),
            quote_shown(&button.name, self.chars)
        );
        if let Some(site) = &button.site {
            words.push_str(&format!("\nPage: {}", shorten(&visible(site), self.chars)));
        }
        words
    }
}

/// `minutes` as a question says them after "the next".
pub(super) fn for_minutes(minutes: u64) -> String {
    match minutes {
        1 => "minute".to_owned(),
        minutes => format!("{minutes} minutes"),
    }
}

/// `safety.send_minutes` as a time.
pub(super) const fn minutes(minutes: u32) -> Duration {
    Duration::from_secs(minutes as u64 * 60)
}
