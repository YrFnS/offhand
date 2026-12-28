//! What an element without a runtime id holds, taken from the answer for
//! the whole window (`held::of_window`) and joined to the tree by its place.
//!
//! A read joins its two answers by runtime id. The cells of a table in an
//! app on a .NET Framework before 4.8 have none, and neither has anything
//! else inside that table. The answer for what they hold was dropped and
//! each was asked again alone (`no_id`): 2000 requests for 500 rows, of
//! which a read came to two thirds in the time it has (issue 398). Two reads
//! of a window at rest then differed, and a read kept nothing of them for a
//! look to compare with (issue 401).
//!
//! That answer lists only the elements that may hold something
//! (`held::condition`), each below the nearest above it that is listed too,
//! or below the window. The tree says of each of its elements whether the
//! answer lists it (`held::listed`). So the two are walked together from the
//! window down: under two elements that are one, those right below it in the
//! answer are held against the nearest listed ones below it in the tree, in
//! their order.
//!
//! What is below such a pair is joined only when all of this holds:
//!
//! - both lists are as long;
//! - every two at one place are one element: they have the same runtime
//!   id, or neither has one and their control type, their name and which of
//!   the Value and RangeValue patterns they have are the same;
//! - no password field is among the elements of the tree that were passed
//!   on the way to that list, since the answer would list right there
//!   whatever came to be inside one;
//! - all of this holds below every two of them that have no runtime id as
//!   well, however deep. So what has no id below an element that has one is
//!   joined all of it or none of it: where one came or went among them, a
//!   place says nothing of the others either.
//!
//! Otherwise nothing is joined below that pair, at any depth, and what is
//! there is asked alone as before. Nothing is guessed.
//!
//! The rule says that the two answers have one shape. It cannot say that the
//! element at a place is the one that was there a moment before: a table of
//! Windows Forms names a cell by its place, so once it was sorted between
//! the two requests every name is where it was and every cell is another.
//! So an element takes from the answer the element itself along with what
//! it holds (`kept`), and the read keeps that one under its handle. The
//! text a read lists is then the text of what its handle acts on, since both
//! are of one element of one answer. That answer has all that the tree's has
//! of an element (`TreeReader::joined_request`), so the one kept is read as
//! any other is. Its name, role, bounds and states in the snapshot are still
//! the tree's, of that place a moment earlier: a line acts on an element
//! only after that read again, through its handle, with the role, the name
//! and the bounds that were listed (`session::fresh` in the core).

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
    /// In the tree: whether it is a password field.
    pub password: bool,
    /// In the tree: whether the answer lists it. In the answer: true.
    pub listed: bool,
    /// In the answer: what it holds, and the element itself. None in the
    /// tree, and for one that did not say what it holds (`unless_alone`).
    pub of: Option<(Held, L)>,
    pub below: Vec<Self>,
}

impl<L> Part<L> {
    /// Whether the answer lists an element of this tree that has no runtime
    /// id: only then is there anything to join by a place.
    pub(super) fn lists_one_without_an_id(&self) -> bool {
        let below = || self.below.iter().any(Self::lists_one_without_an_id);
        self.listed && self.id.is_none() || below()
    }
}

/// What was joined to an element of the tree, and to each below it in the
/// order of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Joined<L = IUIAutomationElement> {
    /// What it holds and the element that holds it, both from one element of
    /// the answer. None for one with a runtime id, which is joined by that,
    /// and for one that nothing was joined to.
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

/// What a read keeps of an element without a runtime id: what it holds, and
/// the element under its handle. Both are `from` one element of the answer
/// where one was joined to it. Else both are its `own`: the tree's element,
/// and what that says when it is asked alone (`ask`). Never the text of the
/// one with the handle of the other: the two need not be one element (the
/// module's note).
pub(super) fn kept<L: Clone>(
    own: &L,
    from: Option<&(Held, L)>,
    ask: impl FnOnce() -> Option<Option<Held>>,
) -> (Option<Option<Held>>, L) {
    match from {
        Some((held, of)) => (Some(Some(held.clone())), of.clone()),
        None => (ask(), own.clone()),
    }
}

/// What the `values` of a window, the answer for what its elements hold,
/// have for the elements of its `tree` that have no runtime id: the rule is
/// the module's.
pub(super) fn join<L: Clone>(tree: &Part<L>, values: &Part<L>) -> Joined<L> {
    let mut joined = Joined::like(tree);
    if !(same(tree, values) && below(tree, values, &mut joined)) {
        joined = Joined::like(tree);
    }
    joined
}

/// Joins what is below `values` to what is below `tree`, which are one
/// element. False where the two do not agree, here or below one of them
/// that has no runtime id: nothing below `tree` is to be joined then.
fn below<L: Clone>(tree: &Part<L>, values: &Part<L>, joined: &mut Joined<L>) -> bool {
    let (mut nearest, mut secret) = (Vec::new(), false);
    listed(tree, joined, &mut nearest, &mut secret);
    let pairs = || nearest.iter().zip(&values.below);
    let agree =
        nearest.len() == values.below.len() && pairs().all(|((part, _), value)| same(part, value));
    if secret || !agree {
        return false;
    }
    for ((part, to), value) in nearest.into_iter().zip(&values.below) {
        if part.id.is_none() {
            to.from.clone_from(&value.of);
        }
        if !below(part, value, to) {
            to.below = Joined::like(part).below;
            // One with a runtime id is that element whatever is below it.
            if part.id.is_none() {
                return false;
            }
        }
    }
    true
}

/// Puts into `nearest` the elements below `tree` that the answer lists
/// right below it, each with where what it holds goes, and says in `secret`
/// whether a password field was passed on the way.
fn listed<'a, L>(
    tree: &'a Part<L>,
    joined: &'a mut Joined<L>,
    nearest: &mut Vec<(&'a Part<L>, &'a mut Joined<L>)>,
    secret: &mut bool,
) {
    for (part, to) in tree.below.iter().zip(&mut joined.below) {
        *secret |= part.password;
        if part.listed {
            nearest.push((part, to));
        } else {
            listed(part, to, nearest, secret);
        }
    }
}

/// Whether an element of the tree and one of the answer are one element, as
/// far as the two say.
fn same<L>(part: &Part<L>, value: &Part<L>) -> bool {
    part.id == value.id && (part.id.is_some() || part.kind == value.kind)
}

/// What an element of the answer holds, from what its cache `read`. One
/// without a runtime id whose cache does not say it is not joined, and is
/// asked alone as it was before there was a join: a read does not fail for
/// it. One with an id fails the read, as it did.
pub(super) fn unless_alone(id: bool, read: Result<Held>) -> Result<Option<Held>> {
    match read {
        Err(_) if !id => Ok(None),
        read => read.map(Some),
    }
}

/// `node` and all below it as the join reads them, from their cache: the
/// tree, or with `values` the answer for what its elements hold.
pub(super) fn part(node: &IUIAutomationElement, values: bool) -> Result<Part> {
    let flag = |property| cache::flag(node, property);
    let control_type = cache::number(node, UIA_ControlTypePropertyId)?;
    let name = cache::text(node, UIA_NamePropertyId)?.unwrap_or_default();
    let valued = flag(UIA_IsValuePatternAvailablePropertyId)?;
    let ranged = flag(UIA_IsRangeValuePatternAvailablePropertyId)?;
    // The answer has no password field: its filter leaves them out.
    let password = !values && flag(UIA_IsPasswordPropertyId)?;
    let id = cache::runtime_id(node)?;
    let of = if values {
        unless_alone(id.is_some(), held::read(node))?
    } else {
        None
    };
    let below = cache::children(node)?;
    Ok(Part {
        id,
        kind: (control_type, name, valued, ranged),
        password,
        listed: values || held::listed(UIA_CONTROLTYPE_ID(control_type), valued, password),
        of: of.map(|held| (held, node.clone())),
        below: below
            .iter()
            .map(|child| part(child, values))
            .collect::<Result<_>>()?,
    })
}

/// Puts what each element of `values` with a runtime id holds into
/// `holdings`.
pub(super) fn by_id(values: &Part, holdings: &mut Holdings) {
    if let (Some(id), Some((held, _))) = (&values.id, &values.of) {
        holdings.insert(id.clone(), held.clone());
    }
    for value in &values.below {
        by_id(value, holdings);
    }
}
