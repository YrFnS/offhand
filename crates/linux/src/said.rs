//! The words of elements that a name and a value alone leave out, asked for
//! after the rest and only of the elements that lack them.
//!
//! - The text of a paragraph, a page or a terminal, which its app gives as
//!   Text and not as a name (`texts`).
//! - A name for a control that has none: that of its label, which the app
//!   names as a relation, or else its description, which is often the tip
//!   of a button that shows a picture alone (`names`).
//!
//! AT-SPI puts U+FFFC in a text where an element is, as a link. A text that
//! is there to be read gets that element's name there, and a name or a value
//! goes without the mark (`plain`).

use offhand_core::error::Error;
use offhand_core::perception::Role;

use crate::action_names::Trip;
use crate::atspi::{self, Fact, Node};
use crate::bus::{Answer, Bus, PROPERTIES, read};
use crate::mapping::{self, Held};
use crate::one::Read;
use zbus::wire::OwnedObjectPath;

/// Stands in a text where an element is.
const OBJECT: char = '\u{fffc}';
/// The relation of a control to its label, as AT-SPI numbers it.
const LABELLED_BY: u32 = 2;
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";

/// `text` without the marks of the elements in it.
pub(crate) fn plain(mut text: String) -> String {
    text.retain(|at| at != OBJECT);
    text
}

/// `text` with `names`, those of the elements in it, where they are. Without
/// the marks when there are more or fewer, as nothing then says which is
/// where.
fn filled(text: &str, names: &[String]) -> String {
    if text.matches(OBJECT).count() != names.len() {
        return plain(text.to_owned());
    }
    let mut parts = text.split(OBJECT);
    let first = parts.next().unwrap_or_default().to_owned();
    let rest = names.iter().zip(parts);
    rest.fold(first, |all, (name, part)| all + name + part)
}

/// Marks the elements of `all`, which holds parents before children, whose
/// text is to be asked for: it is no name and no value of theirs, no element
/// below them has the words, and they are no part of a field, whose text is
/// the field's to give or to keep.
pub(crate) fn mark(all: &mut [Read]) {
    let mut in_field = vec![false; all.len()];
    for place in 0..all.len() {
        let one = &all[place];
        let field = one.facts.held() == Held::Text || one.facts.password();
        in_field[place] = field || in_field[one.holder];
        let says = |child: &usize| {
            let child = &all[*child];
            mapping::role(child.facts.role) == Role::Text && !child.name.is_empty()
        };
        let reads = one.facts.text && one.name.is_empty() && one.value.is_none();
        let reads = reads && !in_field[place] && !one.children.iter().any(says);
        all[place].reads_text = reads;
    }
}

/// Gives each of `things` that is marked its text: as the name of one that
/// is there to be read, as any label has its text, and else as its value.
pub(crate) fn texts(bus: &mut Bus, mut things: Vec<&mut Read>, trip: Trip) -> Result<(), Error> {
    things.retain(|one| one.reads_text && !one.gone);
    let asked = ask(bus, things.iter().map(|one| &one.node), Fact::Text)?;
    let said = trip(bus, &asked)?;
    let mut texts: Vec<String> = said
        .iter()
        .map(|said| read(said).unwrap_or_default())
        .collect();
    let holds = |text: &String| text.contains(OBJECT) && !plain(text.clone()).trim().is_empty();
    let holding: Vec<usize> = (0..texts.len()).filter(|&at| holds(&texts[at])).collect();
    let asked = holding.iter().map(|&at| &things[at].node);
    let asked = ask(bus, asked, Fact::Children)?;
    let inside: Vec<Vec<Node>> = trip(bus, &asked)?.iter().map(atspi::nodes).collect();
    let mut names = named(bus, &inside, trip)?;
    for (at, names) in holding.into_iter().zip(&mut names) {
        texts[at] = filled(&texts[at], names);
    }
    for (one, text) in things.into_iter().zip(texts) {
        let text = plain(text);
        if text.trim().is_empty() {
            continue;
        }
        if mapping::role(one.facts.role) == Role::Text {
            one.name = text;
        } else {
            one.value = Some(text);
        }
    }
    Ok(())
}

/// Gives each of `things` that a person acts on or looks at and that has no
/// name that of its label, or else its description.
pub(crate) fn names(bus: &mut Bus, mut things: Vec<&mut Read>, trip: Trip) -> Result<(), Error> {
    things.retain(|one| {
        let used = one.facts.capabilities().any() || one.facts.password();
        let seen = mapping::role(one.facts.role) == Role::Image;
        one.name.is_empty() && !one.gone && (used || seen)
    });
    let mut asked = Vec::new();
    for one in &things {
        let (app, path) = (one.node.app.as_str(), one.node.path.as_str());
        asked.push(bus.method(app, path, ACCESSIBLE, "GetRelationSet", &())?);
        let described = (ACCESSIBLE, "Description");
        asked.push(bus.method(app, path, PROPERTIES, "Get", &described)?);
    }
    let said = trip(bus, &asked)?;
    let (said, _) = said.as_chunks::<2>();
    let labels: Vec<Vec<Node>> = said.iter().map(|[related, _]| labels(related)).collect();
    let labels = named(bus, &labels, trip)?;
    for ((one, [_, described]), labels) in things.into_iter().zip(said).zip(labels) {
        let label = labels.join(" ");
        one.name = if label.trim().is_empty() {
            plain(atspi::held(described).unwrap_or_default())
        } else {
            label
        };
    }
    Ok(())
}

/// The elements that `related`, what an element is related to, names as its
/// label.
fn labels(related: &Answer) -> Vec<Node> {
    type Related = Vec<(u32, Vec<(String, OwnedObjectPath)>)>;
    let related: Related = read(related).unwrap_or_default();
    let labels = related.into_iter().filter(|(how, _)| *how == LABELLED_BY);
    let labels = labels.flat_map(|(_, labels)| labels);
    let labels = labels.map(|(app, path)| Node {
        app,
        path: path.as_str().to_owned(),
    });
    labels.collect()
}

/// The names of the elements of each of `lists`.
fn named(bus: &mut Bus, lists: &[Vec<Node>], trip: Trip) -> Result<Vec<Vec<String>>, Error> {
    let asked = ask(bus, lists.iter().flatten(), Fact::Name)?;
    let mut said = trip(bus, &asked)?.into_iter();
    let name = |said: Answer| plain(atspi::held(&said).unwrap_or_default());
    let lists = lists.iter();
    Ok(lists
        .map(|list| said.by_ref().take(list.len()).map(name).collect())
        .collect())
}

fn ask<'a>(
    bus: &mut Bus,
    nodes: impl Iterator<Item = &'a Node>,
    fact: Fact,
) -> Result<Vec<zbus::message::Message>, Error> {
    nodes.map(|node| atspi::ask(bus, node, fact)).collect()
}
