//! What a caller is shown of a window after its lines: all of it when that
//! is short, and otherwise what became of what it was shown before, when that
//! is. Either way it is told which elements are new, which read otherwise
//! than before and which are gone.
//!
//! The window is itself, whatever its title. Any other element is the one of the
//! list before that reads the same and that the
//! OS says it is (`RawElement::identity`): of five `Delete` buttons it is told
//! which one went. Then it is one that reads the same, in their order, since an
//! app can give the rows of a list their identity by their place, and can
//! build its controls anew. Then, reading otherwise, it is the one the OS says,
//! or else the only one left of its role and name. Whatever is left after that
//! is new, or gone. To read the same is with nothing cut: a change in what the
//! snapshot cuts is a change too.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

use super::cut::Most;
use super::element::Element;
use super::text_form::{line, words};
use super::view::View;
use crate::text::quote;

/// The most characters of a name and of a value that say what an element
/// was, and the most elements that are named as gone.
const WAS_CHARS: usize = 40;
const GONE: usize = 10;

/// The most stretches of numbers that moved which are worth telling.
const STRETCHES: usize = 5;

/// The text of `now`: whole when it holds at most `chars` characters, and
/// otherwise the lines of what the list `before`, of snapshot `number`, does
/// not have. When those are more than `chars` too, as after another page
/// came, or there is no list before it, it is the whole list all the same:
/// a caller that is shown a part would only ask for the rest. What the whole
/// list has beside `before` is told in one line above it.
pub fn after(now: &View<'_>, before: Option<(u64, &View<'_>)>, chars: usize) -> String {
    let whole = now.to_text();
    let fits = |text: &str| text.chars().count() <= chars;
    let Some((number, before)) = before else {
        return whole;
    };
    let pairs = Pairs::of(now, before);
    if !fits(&whole) {
        let part = pairs.lines(now, number);
        if fits(&part) {
            return part;
        }
    }
    pairs.named(now, number) + &whole
}

/// The elements of two lists of a window, each with the one it was.
struct Pairs<'a> {
    /// For each element of the list now, in its order, the one it was.
    was: Vec<Option<&'a Element>>,
    gone: Vec<&'a Element>,
}

impl<'a> Pairs<'a> {
    fn of(now: &View<'_>, before: &View<'a>) -> Self {
        let mut was = vec![None; now.elements().len()];
        let mut left: Vec<&'a Element> = before.elements().to_vec();
        // The window is itself, whatever its title says now.
        let own = |view: &View<'_>| {
            let mut elements = view.elements().iter().rev();
            elements
                .find(|element| element.depth == 0)
                .map(|own| own.id)
        };
        let (own_now, own_was) = (own(now), own(before));
        let is_own = |element: &Element, own| (Some(element.id) == own).then_some(());
        pair(
            (now.elements(), |element| is_own(element, own_now), &mut was),
            (&mut left, |element| is_own(element, own_was)),
            true,
        );
        let same = |element: &Element, view: &View<'_>| {
            let identity = view.identity(element.id)?;
            Some((identity, element.role.word()))
        };
        let both =
            |element: &Element, view: &View<'_>| Some((same(element, view)?, unnumbered(element)));
        pair(
            (now.elements(), |element| both(element, now), &mut was),
            (&mut left, |element| both(element, before)),
            true,
        );
        let said = |element: &Element| Some(unnumbered(element));
        pair((now.elements(), said, &mut was), (&mut left, said), false);
        pair(
            (now.elements(), |element| same(element, now), &mut was),
            (&mut left, |element| same(element, before)),
            true,
        );
        let named = |element: &Element| {
            let named = !element.name.is_empty();
            named.then(|| (element.role.word(), element.name.clone()))
        };
        pair((now.elements(), named, &mut was), (&mut left, named), true);
        Self { was, gone: left }
    }

    /// Each element now, with what became of it. None when it reads as it did.
    fn news<'b>(
        &'b self,
        now: &'b View<'_>,
    ) -> impl Iterator<Item = (&'b Element, Option<Option<&'a Element>>)> {
        now.elements().iter().zip(&self.was).map(|(element, was)| {
            let same = was.is_some_and(|was| unnumbered(was) == unnumbered(element));
            (*element, (!same).then_some(*was))
        })
    }

    /// The one line that says what a whole list has that is not in snapshot
    /// `number`, and what it lacks. Nothing when they read the same.
    fn named(&self, now: &View<'_>, number: u64) -> String {
        let ids = |new: bool| {
            let of = |(element, news): (&Element, Option<Option<_>>)| {
                news.filter(|was| was.is_none() == new).map(|_| element.id)
            };
            self.news(now).filter_map(of).collect::<Vec<u32>>()
        };
        let told = [("new", ids(true)), ("changed", ids(false))];
        let told = told.iter().filter(|(_, ids)| !ids.is_empty());
        let mut told: Vec<String> = told
            .map(|(what, ids)| format!("{what} {}", stretches(ids)))
            .collect();
        told.extend(self.gone());
        if told.is_empty() {
            return String::new();
        }
        format!("since snapshot {number}: {}\n", told.join("; "))
    }

    /// What is no longer there, by the lines it had.
    fn gone(&self) -> Option<String> {
        let first = self.gone.iter().take(GONE);
        let first: Vec<String> = first.map(|element| element.printed(WAS_CHARS)).collect();
        let more = match self.gone.len().saturating_sub(GONE) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        (!first.is_empty()).then(|| format!("gone {}{more}", first.join(", ")))
    }

    /// The lines of what is new or reads otherwise, in the order of the
    /// window, under one that counts it all, then what is gone.
    fn lines(&self, now: &View<'_>, number: u64) -> String {
        let (mut text, mut part) = (String::new(), None);
        let (mut new, mut changed) = (0_usize, 0_usize);
        for (element, news) in self.news(now) {
            let Some(was) = news else { continue };
            // Which of the windows it is in: a dialog that just opened is
            // what a caller has to see.
            if let Some(heading) = now.heading(element.id, &mut part) {
                text.push_str(heading);
                text.push('\n');
            }
            text.push_str(if was.is_some() { "changed " } else { "new " });
            line(&mut text, 0, element, now.most);
            if let Some(was) = was.map(|was| before_that(was, element)) {
                text.truncate(text.trim_end().len());
                text.push_str(&was);
                text.push('\n');
            }
            *(if was.is_some() {
                &mut changed
            } else {
                &mut new
            }) += 1;
        }
        if let Some(gone) = self.gone() {
            text.push_str(&gone);
            text.push('\n');
        }
        format!(
            "since snapshot {number}: {new} new, {changed} changed, {} gone; the other {} read as \
             before, {}\n{text}{}",
            self.gone.len(),
            now.elements().len() - new - changed,
            self.numbers(now),
            now.left_out()
        )
    }

    /// What became of the numbers of the elements that read as they did.
    fn numbers(&self, now: &View<'_>) -> String {
        // First and last, as they were, and the number of the first now.
        let mut moved: Vec<(u32, u32, u32)> = Vec::new();
        let mut apart = true;
        for (element, was) in now.elements().iter().zip(&self.was) {
            let Some(was) = was.filter(|was| was.id != element.id) else {
                apart |= was.is_some();
                continue;
            };
            let on = |(first, last, to): &&mut (u32, u32, u32)| {
                was.id > *last && was.id - *first == element.id.wrapping_sub(*to)
            };
            match moved.last_mut().filter(|_| !apart).filter(on) {
                Some((_, last, _)) => *last = was.id,
                None => moved.push((was.id, was.id, element.id)),
            }
            apart = false;
        }
        if moved.is_empty() {
            return "with the same numbers".to_owned();
        }
        if moved.len() > STRETCHES {
            return "with new numbers: observe with `text`, `role` or `within` to reach one of them"
                .to_owned();
        }
        let told = moved.iter().map(|(first, last, to)| {
            let (was, now) = (range(*first, *last), range(*to, to + (last - first)));
            format!("{was} now {now}")
        });
        let told: Vec<String> = told.collect();
        format!("with the same numbers but {}", told.join(", "))
    }
}

/// Finds for each element of `now` that is no pair yet the one in `left` with
/// its key, and takes that out of there. With `only`, a key counts when each
/// list has one element of it; otherwise they go by their order.
fn pair<'a, K: Eq + Hash>(
    (now, key_now, was): (
        &[&Element],
        impl Fn(&Element) -> Option<K>,
        &mut [Option<&'a Element>],
    ),
    (left, key_was): (&mut Vec<&'a Element>, impl Fn(&Element) -> Option<K>),
    only: bool,
) {
    let mut before: HashMap<K, VecDeque<&'a Element>> = HashMap::new();
    for element in left.iter() {
        if let Some(key) = key_was(element) {
            before.entry(key).or_default().push_back(element);
        }
    }
    let mut wanted: HashMap<K, Vec<usize>> = HashMap::new();
    for (at, element) in now.iter().enumerate().filter(|(at, _)| was[*at].is_none()) {
        if let Some(key) = key_now(element) {
            wanted.entry(key).or_default().push(at);
        }
    }
    let mut taken = Vec::new();
    for (key, places) in wanted {
        let Some(found) = before.get_mut(&key) else {
            continue;
        };
        if only && (places.len(), found.len()) != (1, 1) {
            continue;
        }
        for (at, element) in places.into_iter().zip(found.drain(..)) {
            was[at] = Some(element);
            taken.push(element.id);
        }
    }
    taken.sort_unstable();
    left.retain(|element| taken.binary_search(&element.id).is_err());
}

/// `, was "row 38"="x" checked`: of `was` what `now` does not have, with its
/// number when that is another. Nothing when `now` only has more.
fn before_that(was: &Element, now: &Element) -> String {
    let mut told = String::new();
    if was.id != now.id {
        told.push_str(&format!(" #{}", was.id));
    }
    if was.name != now.name {
        told.push(' ');
        told.push_str(&quote(&was.name, WAS_CHARS));
    }
    if was.value != now.value {
        let value = was.value.as_deref();
        let value = value.map(|value| format!(" ={}", quote(value, WAS_CHARS)));
        told.push_str(&value.unwrap_or_else(|| " with no value".to_owned()));
    }
    let has = words(now);
    let has: Vec<&str> = has.split(' ').collect();
    let had = words(was);
    for word in had.split(' ').filter(|word| !has.contains(word)) {
        told.push(' ');
        told.push_str(word);
    }
    if told.is_empty() {
        told
    } else {
        format!(", was{told}")
    }
}

/// `#4-#9`, or `#4` alone.
fn range(first: u32, last: u32) -> String {
    if first == last {
        format!("#{first}")
    } else {
        format!("#{first}-#{last}")
    }
}

/// Numbers in their order, those that follow each other as one range.
fn stretches(ids: &[u32]) -> String {
    let mut found: Vec<(u32, u32)> = Vec::new();
    for id in ids {
        match found.last_mut().filter(|(_, last)| last + 1 == *id) {
            Some((_, last)) => *last = *id,
            None => found.push((*id, *id)),
        }
    }
    let told: Vec<String> = found.iter().map(|(from, to)| range(*from, *to)).collect();
    told.join(" ")
}

/// The line of `element` without its number, which a change elsewhere in the
/// window moves, and with all of its name and value: a change in what the
/// snapshot cuts is a change too.
fn unnumbered(element: &Element) -> String {
    let mut text = String::new();
    let unnumbered = Element {
        id: 0,
        ..element.clone()
    };
    line(&mut text, 0, &unnumbered, Most::WHOLE);
    text
}
