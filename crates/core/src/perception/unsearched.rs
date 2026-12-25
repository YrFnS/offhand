//! What a search of a snapshot did not look through: the rows of a list
//! that its app made no element for, and the part of a long text that the
//! app did not give. Without a word of it, a search that finds nothing
//! there reads as if there were nothing.

use serde_json::Value;

use super::element::Element;
use crate::text::quote;

/// The most lists or texts a note names, and the most characters of a name.
const NAMED: usize = 3;
const NAMED_CHARS: usize = 40;

/// The elements in the reach of a search that were not read whole.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Unsearched<'a> {
    /// The lists with rows that are not loaded (`State::rows_unread`).
    rows: Vec<&'a Element>,
    /// The texts of which only a part was read (`State::text_unread`).
    texts: Vec<&'a Element>,
}

impl<'a> Unsearched<'a> {
    /// Those a search for a text or a name does not look through.
    pub fn of(elements: &'a [Element]) -> Self {
        let that = |unread: fn(&Element) -> bool| {
            let found = elements.iter().filter(|element| unread(element));
            found.collect()
        };
        Self {
            rows: that(|element| element.state.rows_unread),
            texts: that(|element| element.state.text_unread),
        }
    }

    /// The same without the texts, for one that does not look into them: it
    /// is after a kind of element, or an element that is named.
    pub fn rows_alone(self) -> Self {
        Self {
            texts: Vec::new(),
            ..self
        }
    }

    /// A line for the lists and one for the texts, each when there are any:
    /// which they are and what to do instead.
    pub fn notes(&self) -> Vec<String> {
        let rows = self.rows.first().map(|first| {
            let sets = |list: &&&Element| {
                let can = list.capabilities;
                list.state.enabled && can.set_value && can.chosen
            };
            let choose = (self.rows.iter().find(sets)).map(|list| {
                let id = list.id;
                format!(", or choose one by its exact name, as `set #{id} \"name\"`")
            });
            let it = match self.rows.len() {
                1 => format!("#{}", first.id),
                _ => "the list".to_owned(),
            };
            format!(
                "rows not searched, as the app has not loaded them, in {}: `scroll` {it} and \
                 search again{}",
                named(&self.rows),
                choose.unwrap_or_default()
            )
        });
        let texts = (!self.texts.is_empty()).then(|| {
            format!(
                "text not searched, as no more than its start was read, in {}: read it by within \
                 and from 0",
                named(&self.texts)
            )
        });
        rows.into_iter().chain(texts).collect()
    }

    /// The ids of the lists and of the texts, None where there are none.
    pub fn json(&self) -> [(&'static str, Option<Value>); 2] {
        let ids = |of: &[&Element]| {
            let ids: Vec<u32> = of.iter().map(|element| element.id).collect();
            (!ids.is_empty()).then(|| ids.into())
        };
        [
            ("rows_unread", ids(&self.rows)),
            ("text_unread", ids(&self.texts)),
        ]
    }
}

/// `#5 list "Files", #9 list "Orders" and 2 more`.
fn named(elements: &[&Element]) -> String {
    let one = |element: &&Element| {
        let (id, role) = (element.id, element.role.word());
        match element.name.as_str() {
            "" => format!("#{id} {role}"),
            name => format!("#{id} {role} {}", quote(name, NAMED_CHARS)),
        }
    };
    let first: Vec<String> = elements.iter().take(NAMED).map(one).collect();
    match elements.len().saturating_sub(NAMED) {
        0 => first.join(", "),
        more => format!("{} and {more} more", first.join(", ")),
    }
}
