//! Each post of a `type` or a `key` line on the agent's own desktop, and
//! what comes before every one of them. `own_input` has the rules, and its
//! numbers are the ones named here; `own_mouse` has the clicks.

use std::iter;

use super::menu::{self, Sends};
use super::own_desktop::no_window;
use super::own_input::holds;
use super::stop_key::StopKey;
use crate::actions::{Command, KeyCombo, KeyPress};
use crate::error::{Error, ErrorCode};
use crate::perception::Snapshot;
use crate::platform::{ElementHandle, Platform, Posted, WindowHandle};
use crate::safety::{self, RiskRules};

/// How many characters of a `type` line go to the platform in one call.
// Fixed: the person's stop is looked for before each of these, so it is also
// how much is typed after they pressed the key, and the agent can edit the
// config file.
const CHUNK: usize = 100;

/// What a `type` or a `key` line is posted under: the rules that say which
/// pages get keys, and the call that judges the rest of a line as a line
/// of its own (`rejudge::again`).
pub(super) struct Posting<'a> {
    pub rules: &'a RiskRules,
    /// `drive.pointer_speed`, for a drag.
    pub speed: u32,
    pub again: &'a mut super::rejudge::Again<'a>,
    /// The session's snapshot, which says what window an element is in.
    pub snapshot: Option<&'a Snapshot>,
}

impl Posting<'_> {
    /// The window the keys of the element `to` are posted to: the window
    /// the session's window owns that holds it, or `window`, the session's.
    pub(super) fn window(
        &self,
        to: ElementHandle,
        window: Option<WindowHandle>,
    ) -> Option<WindowHandle> {
        let owned = self.snapshot.and_then(|snapshot| snapshot.owned_of(to));
        owned.or(window)
    }
}

/// `refused` while the person is not shown the agent's own desktop: posted
/// input runs there only while the watch window is there to be seen, and
/// no setting lets it run unseen. Asked of the platform each time, at the
/// moment before a post: a window that was there a moment ago is no answer.
pub(super) fn shown(platform: &mut dyn Platform) -> Result<(), Error> {
    if platform.shown_to_person() {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "on the agent's own desktop `type`, `key` and the posted mouse run only while the watch \
         window shows that desktop to the person, and it is not there now. The setting \
         `watch.show` turns it on, and it stays off for a run started with `--no-watch`",
    ))
}

/// `unsupported` for the element `to` of `window` when a page draws it
/// (`Platform::page`) whose address `open` would not go to without
/// approval (`RiskRules::page_takes_keys`): a browser's own pages, its
/// developer tools, whose console runs what is typed as script in the page
/// beside it, a file, and a page that gives no address. Asked before the
/// gate and again before every post, since a page can go elsewhere between
/// two. An element that no page draws is the platform's to judge.
pub(super) fn page(
    platform: &mut dyn Platform,
    window: WindowHandle,
    to: ElementHandle,
    rules: &RiskRules,
) -> Result<(), Error> {
    let Some(address) = platform.page(window, to)? else {
        return Ok(());
    };
    if rules.page_takes_keys(&address) {
        return Ok(());
    }
    // The start of the address only: the rest can be long, or a secret.
    let in_scheme = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    let named = address.split_once(':').map(|(scheme, _)| scheme);
    let at = match named.filter(|scheme| !scheme.is_empty() && scheme.chars().all(in_scheme)) {
        Some(scheme) => format!("its address starts `{scheme}:`"),
        None => "it gives no address".to_owned(),
    };
    Err(Error::new(
        ErrorCode::Unsupported,
        format!(
            "on the agent's own desktop `type` and `key` go to an element of a page only when \
             the page's address is one `open` goes to without approval (the setting \
             `safety.open_schemes`), and of this element's page {at}: a browser's own pages, \
             its developer tools and a file it shows get no posted keys. Nothing was posted. \
             `open \"https://...\"` goes to a web address"
        ),
    ))
}

/// `owned`, a window the session's window owns, unless a page draws its
/// element `to`: then `refused`. Keys reached an element of a page in
/// runs where the session's own window showed the page; no run posted
/// keys for a page that a menu, a bubble or a dialog of the window shows,
/// so those stay refused, as they were before such windows were read.
pub(super) fn no_page(
    platform: &mut dyn Platform,
    owned: WindowHandle,
    to: ElementHandle,
) -> Result<WindowHandle, Error> {
    if platform.page(owned, to)?.is_none() {
        return Ok(owned);
    }
    Err(Error::new(
        ErrorCode::Refused,
        "on the agent's own desktop `type` and `key` go to an element of a page only in the \
         session's own window, and this element's page is shown by a window that one owns: a \
         menu, a bubble or a dialog. Nothing was posted and nobody was asked",
    ))
}

/// `error`, for a line that stopped part way, with how much of it was
/// posted before: `sent` of its `all` `things`.
pub(super) fn after(sent: usize, all: usize, things: &str, error: Error) -> Error {
    if sent == 0 {
        return error;
    }
    let message = &error.message;
    let told = format!("the first {sent} of the {all} {things} were posted, and then: {message}");
    Error::new(error.code, told)
}

/// The parts a text is posted in, each with a new ask of the platform:
/// one ends after a tab or a line break, which can move the keyboard, and
/// holds `CHUNK` characters at most.
fn parts(mut rest: &[char]) -> Vec<&[char]> {
    let mut parts = Vec::new();
    while !rest.is_empty() {
        let moves = |typed: &char| safety::moves_keyboard(*typed);
        let end = rest.iter().position(moves).map_or(rest.len(), |at| at + 1);
        let (part, after) = rest.split_at(end.min(CHUNK));
        parts.push(part);
        rest = after;
    }
    parts
}

/// Posts `text` to the typing target `to` in `parts`, with a look at the
/// stop key before each part after the first: a stop ends the line there,
/// and what was posted stays posted. So does a watch window that is gone
/// before a part (`shown`), and a page that went to an address that gets
/// no keys (`page`). What follows a tab or a line break is judged again
/// first, as a `type` line of its own (`posting.again`): the target is
/// read once more, and the platform asks that element for the keyboard. A
/// line break written as two characters is one, as in drive mode.
pub(super) fn text(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    to: ElementHandle,
    text: &str,
    stop_key: &mut StopKey,
    posting: Posting<'_>,
) -> Result<(), Error> {
    let window = window.ok_or_else(no_window)?;
    let characters: Vec<char> = text.replace("\r\n", "\n").chars().collect();
    let mut sent = 0;
    for part in parts(&characters) {
        if sent > 0 {
            stop_key.check(platform)?;
        }
        let mut post = || {
            if sent > 0 && safety::moves_keyboard(characters[sent - 1]) {
                let text = characters[sent..].iter().collect();
                (posting.again)(platform, &Command::Type { text }, None)?;
                // The question may have stayed open for seconds, and the
                // person may have stopped the session meanwhile.
                stop_key.check(platform)?;
            }
            shown(platform)?;
            menu::clear(platform, window, Sends::Keys)?;
            page(platform, window, to, posting.rules)?;
            let text = part.iter().collect();
            platform.post(window, &Posted::Text { to, text })
        };
        post().map_err(|error| after(sent, characters.len(), "characters", error))?;
        sent += part.len();
    }
    Ok(())
}

/// Posts each of `presses` to the typing target `to`, as often as it
/// repeats, with a look at the stop key before each key after the first,
/// as between the parts of a text, and at the watch window and the page's
/// address before every key. Nothing is posted when one of them is one that
/// `holds` refuses.
pub(super) fn keys(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    to: ElementHandle,
    presses: &[KeyPress],
    stop_key: &mut StopKey,
    rules: &RiskRules,
) -> Result<(), Error> {
    holds(presses)?;
    let window = window.ok_or_else(no_window)?;
    let all = presses.iter().map(|press| usize::from(press.repeat)).sum();
    let keys = presses
        .iter()
        .flat_map(|press| iter::repeat_n(press.combo, usize::from(press.repeat)));
    for (index, KeyCombo { key, modifiers }) in keys.enumerate() {
        if index > 0 {
            stop_key.check(platform)?;
        }
        let sends = if modifiers.is_empty() {
            Sends::key(key)
        } else {
            Sends::Keys
        };
        let press = Posted::Key { to, key }.held(modifiers);
        let posted = shown(platform)
            .and_then(|()| menu::clear(platform, window, sends))
            .and_then(|()| page(platform, window, to, rules))
            .and_then(|()| platform.post(window, &press));
        posted.map_err(|error| after(index, all, "keys", error))?;
    }
    Ok(())
}
