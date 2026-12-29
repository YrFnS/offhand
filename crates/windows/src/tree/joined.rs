//! The elements of a window that have no runtime id, taken from the second
//! answer of a read (`held::of_window`) in place of the tree's.
//!
//! A read joins its two answers by runtime id. The cells of a table in an
//! app on a .NET Framework before 4.8 have none, and neither has anything
//! else inside that table. The answer for what they hold was dropped and
//! each was asked again alone (`no_id`): 2000 requests for 500 rows, of
//! which a read came to two thirds in the time it has (issue 398). Two reads
//! of a window at rest then differed, and a read kept nothing of them for a
//! look to compare with (issue 401).
//!
//! Only a runtime id says that an element of one answer is an element of
//! the other. A place does not, and neither does a name: a table of Windows
//! Forms names a row and a cell by their place, so once it was sorted
//! between the two requests every name is where it was and every row is
//! another. A line that acts does not catch it: before it acts it compares
//! the role and the name of the element with those listed, and the bounds as
//! well only before it uses the mouse (`still` and `there` in the core's
//! `session/fresh.rs`). So nothing that a read lists of an element without
//! an id is put together from two answers.
//!
//! A region is all that has no runtime id below one element that has one,
//! down to the next elements below it that have one. For a window with an
//! element without an id that may hold something, the second request
//! fetches every element that is no password field, each with all that the
//! tree's request fetches and with what it holds, and keeps its link to the
//! live element (`TreeReader::joined_request`). A region is listed from that
//! answer alone: each element of it is the answer's element at that place
//! (`own`). The element kept under its handle, its name, role, bounds and
//! states, what it holds, and its order among those beside it are all that
//! one's, and the tree's element gives nothing. The two answers meet only at
//! elements with a runtime id: the one above the region, and those below it.
//!
//! A region is the answer's only when the answer has it as the tree does:
//!
//! - the element above it and every element of it have as many elements
//!   right below them in both;
//! - every two at one place have the same runtime id, or have none and the
//!   same control type, name and Value and RangeValue patterns;
//! - none of it is a password field in the tree, and neither it nor the
//!   element above it says in the answer that it is one;
//! - the answer says of each of it what it holds.
//!
//! Otherwise all of the region is the tree's, and each of it is asked alone
//! for what it holds, as before. Nothing is guessed.
//!
//! The second request leaves out password fields, so what one holds is never
//! asked for, and nothing is joined below one that the tree has: its place
//! is empty in the answer.
//!
//! A limit, which `docs/limits.md` tells too: the text of an element inside
//! a password field can be listed as plain text. The answer lists what is
//! inside a password field where the field, which it leaves out, would be,
//! so it cannot say that an element is inside one. If the app puts a
//! password field in the place of an element without an id between the two
//! requests, and inside the field is one element of the same control type,
//! name and patterns, the region is as the tree has it and is the answer's:
//! that element is listed with what it holds, as no password. Before the
//! join it was not: such an element was asked alone through the tree's own
//! element, which the tree had read outside any password field. A window
//! built to do this did it; no control that comes with Windows was found to.
//!
//! One request cannot close it. A cache request fetches the same properties
//! of every element in its view, so one that lists password fields asks
//! what they hold; its scope cannot take in a parent; and no property says
//! what an element is inside ("Caching UI Automation Properties and Control
//! Patterns" and "Automation Element Property Identifiers", Microsoft
//! Learn). A third request, for any password field after the second answer,
//! leaves the time between the two open and doubled the read of a table of
//! 500 rows.

use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
    UIA_NamePropertyId,
};
use windows::core::Result;

use super::held::{self, Held, Holdings};
use crate::cache;

/// What the join reads of one element, of the tree or of the answer. `L` is
/// the live element, which a test stands a number in for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Part<L = IUIAutomationElement> {
    pub id: Option<Vec<i32>>,
    /// Its control type, its name, and whether it has the Value pattern and
    /// the RangeValue pattern.
    pub kind: (i32, String, bool, bool),
    /// Whether it says that it is a password field.
    pub password: bool,
    /// Whether it may hold something (`held::listed`).
    pub listed: bool,
    /// In the answer: what it holds, and the element itself. None in the
    /// tree, for one with a runtime id that may hold nothing, and for one
    /// that did not say what it holds (`unless_alone`).
    pub of: Option<(Held, L)>,
    pub below: Vec<Self>,
}

impl<L> Part<L> {
    /// Whether an element of this tree may hold something and has no
    /// runtime id: only then is there a region to take from the answer.
    pub(super) fn lists_one_without_an_id(&self) -> bool {
        let below = || self.below.iter().any(Self::lists_one_without_an_id);
        self.listed && self.id.is_none() || below()
    }
}

/// What was joined to an element of the tree, and to each below it in the
/// order of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Joined<L = IUIAutomationElement> {
    /// For an element of a region that is the answer's: the answer's
    /// element at its place, and what that holds. None for every other.
    pub from: Option<(Held, L)>,
    pub below: Vec<Self>,
}

impl<L> Joined<L> {
    /// Nothing joined to `tree` or below it.
    fn like(tree: &Part<L>) -> Self {
        Self {
            from: None,
            below: tree.below.iter().map(Self::like).collect(),
        }
    }

    /// What was joined to the element at the place `at` of the tree below
    /// the one that `joined` is of. None below one that has nothing joined.
    pub(super) fn at(joined: Option<&Self>, at: usize) -> Option<&Self> {
        joined?.below.get(at)
    }
}

/// The element that a read lists and keeps under a handle where the tree
/// has `node`, and what was joined to it: the answer's element and what
/// that holds, both of `joined`, or `node` itself with nothing. All that is
/// listed is read of the element this gives, and of no other.
pub(super) fn own<'a, L>(node: &'a L, joined: Option<&'a Joined<L>>) -> (&'a L, Option<&'a Held>) {
    match joined.and_then(|joined| joined.from.as_ref()) {
        Some((held, of)) => (of, Some(held)),
        None => (node, None),
    }
}

/// The regions of `tree` that are the `answer`'s, each element of them with
/// the answer's element at its place: the rule is the module's.
pub(super) fn join<L: Clone>(tree: &Part<L>, answer: &Part<L>) -> Joined<L> {
    let mut joined = Joined::like(tree);
    if tree.id.is_some() && tree.id == answer.id {
        below_one_with_an_id(tree, answer, &mut joined);
    }
    joined
}

/// Joins what is below `tree` and `answer`, which are one element by their
/// runtime id: the region right below it where the two agree, and what is
/// below each element with an id there.
fn below_one_with_an_id<L: Clone>(tree: &Part<L>, answer: &Part<L>, joined: &mut Joined<L>) {
    if tree.password || answer.password {
        return;
    }
    let agree = agree(tree, answer);
    for (at, (part, to)) in tree.below.iter().zip(&mut joined.below).enumerate() {
        let beside = answer.below.get(at);
        let Some(id) = &part.id else {
            if let Some(value) = beside.filter(|_| agree) {
                in_a_region(part, value, to);
            }
            continue;
        };
        // shortcut: where the two lists differ, the answer's is searched
        // once for each element with an id; look it up by id when a window
        // with thousands of those below one element shows this as time.
        let same = |value: &&Part<L>| value.id.as_ref() == Some(id);
        let found = || answer.below.iter().find(same);
        if let Some(value) = beside.filter(same).or_else(found) {
            below_one_with_an_id(part, value, to);
        }
    }
}

/// Takes for `tree`, an element of a region where the two agree, the
/// answer's element at its place, and so for all of the region below it.
fn in_a_region<L: Clone>(tree: &Part<L>, answer: &Part<L>, joined: &mut Joined<L>) {
    joined.from.clone_from(&answer.of);
    let pairs = tree.below.iter().zip(&answer.below);
    for ((part, value), to) in pairs.zip(&mut joined.below) {
        if part.id.is_some() {
            below_one_with_an_id(part, value, to);
        } else {
            in_a_region(part, value, to);
        }
    }
}

/// Whether the answer has the region right below `tree` as the tree has
/// it, down to the elements with a runtime id below it: the rule is the
/// module's.
fn agree<L>(tree: &Part<L>, answer: &Part<L>) -> bool {
    let one = |(part, value): (&Part<L>, &Part<L>)| {
        let neither_secret = !part.password && !value.password;
        let alike = part.kind == value.kind && neither_secret && value.of.is_some();
        part.id == value.id && (part.id.is_some() || alike && agree(part, value))
    };
    tree.below.len() == answer.below.len() && tree.below.iter().zip(&answer.below).all(one)
}

/// What an element of the answer holds, from what its cache `read`. One
/// without a runtime id whose cache does not say it is not joined, nor is
/// its region, and each of that is asked alone as it was before there was a
/// join: a read does not fail for it. One with an id fails the read, as it
/// did.
pub(super) fn unless_alone(id: bool, read: Result<Held>) -> Result<Option<Held>> {
    match read {
        Err(_) if !id => Ok(None),
        read => read.map(Some),
    }
}

/// `node` and all below it as the join reads them, from their cache: the
/// tree, or the `answer` for the elements of a window and what they hold.
pub(super) fn part(node: &IUIAutomationElement, answer: bool) -> Result<Part> {
    let flag = |property| cache::flag(node, property);
    let control_type = cache::number(node, UIA_ControlTypePropertyId)?;
    let name = cache::text(node, UIA_NamePropertyId)?.unwrap_or_default();
    let valued = flag(UIA_IsValuePatternAvailablePropertyId)?;
    let ranged = flag(UIA_IsRangeValuePatternAvailablePropertyId)?;
    let password = flag(UIA_IsPasswordPropertyId)?;
    let listed = held::listed(UIA_CONTROLTYPE_ID(control_type), valued, password);
    let id = cache::runtime_id(node)?;
    // Of those with an id, only one that may hold something is told, as by
    // the request that asks for those alone. Never a password field.
    let of = if answer && !password && (listed || id.is_none()) {
        unless_alone(id.is_some(), held::read(node))?
    } else {
        None
    };
    let below = cache::children(node)?;
    Ok(Part {
        id,
        kind: (control_type, name, valued, ranged),
        password,
        listed,
        of: of.map(|held| (held, node.clone())),
        below: below
            .iter()
            .map(|child| part(child, answer))
            .collect::<Result<_>>()?,
    })
}

/// Puts what each element of `answer` with a runtime id holds into
/// `holdings`.
pub(super) fn by_id(answer: &Part, holdings: &mut Holdings) {
    if let (Some(id), Some((held, _))) = (&answer.id, &answer.of) {
        holdings.insert(id.clone(), held.clone());
    }
    for value in &answer.below {
        by_id(value, holdings);
    }
}
