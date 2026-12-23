//! The whole text of one element, in pieces. A snapshot cuts every name
//! and value, so that it stays short; this is the way to what it cut.

use serde_json::{Value, json};

use super::cut::Most;
use super::element::Element;
use super::role::Role;
use super::snapshot::Snapshot;
use super::view::{no_element, subtree};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::platform::ElementHandle;
use crate::safety::secret_field;
use crate::text::{quote, shorten};

/// A part of an element's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The element's id in the snapshot, its role and its name.
    pub id: u32,
    pub role: Role,
    pub name: String,
    /// How many characters of the text come before this piece.
    pub from: usize,
    pub text: String,
    /// Where the next piece starts. None when this one ends the text.
    pub more_from: Option<usize>,
    /// Whether the text up to where the last piece of it ended is no longer
    /// what it was then, so that the pieces do not make one text. Only a
    /// `Session` knows of a last one.
    pub changed: bool,
}

impl Snapshot {
    /// The text of the element `id` from its character `from` on, at most
    /// `limits.text_piece_chars` of it: what a snapshot with these limits
    /// cuts of its line, as `text_of` says. `read` is `Platform::text`.
    ///
    /// `read` is not called, and nothing is given, for a password field and
    /// one for the details of a payment card, for an element inside one, and
    /// for an element with one inside it: `refused`. An `id` the snapshot
    /// does not have and a `from` past the end are `invalid_args`.
    pub fn text(
        &self,
        id: u32,
        from: usize,
        limits: &Limits,
        read: impl FnOnce(ElementHandle, usize) -> Result<Option<String>, Error>,
    ) -> Result<Piece, Error> {
        let (element, handle) = self.readable(id)?;
        let to = from.saturating_add(limits.text_piece_chars);
        let whole = text_of(element, limits, to, |most| read(handle, most))?;
        Piece::of(element, &whole, from, limits.text_piece_chars)
    }

    /// The element `id` and its handle, `refused` when its text is not to
    /// be read.
    pub(crate) fn readable(&self, id: u32) -> Result<(&Element, ElementHandle), Error> {
        let within = subtree(self.elements(), id).ok_or_else(|| no_element(id))?;
        let handle = self.handle(id).ok_or_else(|| no_element(id))?;
        let element = &within[0];
        if within.iter().any(hides) || self.inside_secret(element) {
            return Err(secret(id));
        }
        Ok((element, handle))
    }

    /// Whether an element that `element` is inside hides its text.
    fn inside_secret(&self, element: &Element) -> bool {
        let mut depth = element.depth;
        let before = self.elements().iter().rev();
        before.skip_while(|e| e.id >= element.id).any(|e| {
            let around = e.depth < depth;
            depth = depth.min(e.depth);
            around && hides(e)
        })
    }
}

fn hides(element: &Element) -> bool {
    secret_field(element).is_some()
}

/// The error for an element whose text is never read.
pub(crate) fn secret(id: u32) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "#{id} is or holds a field for a password or for card details, whose text is never \
             read; ask for an element beside it"
        ),
    )
}

/// All a snapshot with `limits` cuts of the line of `element`: its name
/// when that is cut, what it holds when that is, and the name, a line break
/// and the rest when both are. When neither is, it is what the element
/// holds, or its name when it holds nothing.
///
/// What it holds is what `read` gives, the first so many characters of what
/// the app shows in it, which a snapshot never has. An app that has no such
/// text gives None, and then it is the element's value. At least `to`
/// characters come back where there are so many, and one more when the text
/// goes on. Which text it is does not depend on `to`.
pub(crate) fn text_of(
    element: &Element,
    limits: &Limits,
    to: usize,
    read: impl FnOnce(usize) -> Result<Option<String>, Error>,
) -> Result<String, Error> {
    let (name, value) = (&element.name, element.value.as_deref().unwrap_or_default());
    let most = Most::of(limits);
    let name_cut = most.name(element) != *name;
    let value_cut = (most.value(element)).is_some_and(|printed| printed != value);
    // Enough to tell the app's text from the two, whatever `to` is.
    let known = name.chars().count().max(value.chars().count());
    let shown = read(to.max(known).saturating_add(1))?;
    let app = shown.is_some();
    let held = shown.filter(|text| !text.is_empty() || !value_cut);
    let held_cut = value_cut || held.as_ref().is_some_and(|text| text != value);
    let held = held.unwrap_or_else(|| value.to_owned());
    Ok(match (name_cut, held_cut && !held.is_empty()) {
        // An app can show the name itself, as a label does.
        (true, true) if !held.starts_with(name.as_str()) => format!("{name}\n{held}"),
        (true, false) => name.clone(),
        (false, false) if held.is_empty() && !app => name.clone(),
        (true | false, true) | (false, false) => held,
    })
}

/// Whether an element of `role` called `name` is `seen` with more at the end
/// of its name: a name that a snapshot with `limits` cuts is a text of its
/// own, which can go on, and a shorter one says which element it is.
pub(crate) fn grew(seen: &Element, role: Role, name: &str, limits: &Limits) -> bool {
    let is_text = Most::of(limits).name(seen) != seen.name;
    role == seen.role && is_text && name.starts_with(&seen.name)
}

impl Piece {
    /// The piece of `whole`, the text of `element`, from character `from`
    /// on, at most `most` characters of it.
    pub(crate) fn of(
        element: &Element,
        whole: &str,
        from: usize,
        most: usize,
    ) -> Result<Self, Error> {
        let mut left = whole.chars();
        let skipped = left.by_ref().take(from).count();
        if skipped < from {
            return Err(Error::new(
                ErrorCode::InvalidArgs,
                format!("the text of #{} has only {skipped} characters", element.id),
            ));
        }
        let text: String = left.by_ref().take(most).collect();
        Ok(Self {
            id: element.id,
            role: element.role,
            name: element.name.clone(),
            from,
            more_from: left.next().map(|_| from + most),
            text,
            changed: false,
        })
    }

    /// A line with the element, its name cut to `name_chars`, and where the
    /// piece starts and the next one does, then a line with the piece,
    /// quoted as in a snapshot. Between them a line that says so when the
    /// text changed.
    pub fn to_text(&self, name_chars: usize) -> String {
        let Self { id, from, text, .. } = self;
        let (role, name) = (self.role.word(), quote(&self.name, name_chars));
        let more = match self.more_from {
            Some(next) => format!("more from {next}"),
            None => "the end".to_owned(),
        };
        let changed = if self.changed {
            "the text before this piece changed since the last one: read it again from 0\n"
        } else {
            ""
        };
        let text = quote(text, usize::MAX);
        format!("#{id} {role} {name} from {from}, {more}:\n{changed}{text}\n")
    }

    /// Every field, the name cut to `name_chars`; `more_from` is null at
    /// the end, and `changed` is there only when the text did.
    pub fn to_json(&self, name_chars: usize) -> Value {
        let Self {
            id,
            role,
            name,
            from,
            text,
            more_from,
            changed,
        } = self;
        let mut form = json!({
            "id": id,
            "role": role.word(),
            "name": shorten(name, name_chars),
            "from": from,
            "text": text,
            "more_from": more_from,
        });
        if *changed {
            form["changed"] = true.into();
        }
        form
    }
}
