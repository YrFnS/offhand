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
//!   whatever came to be inside one.
//!
//! Otherwise nothing is joined below that pair, at any depth, and what is
//! there is asked alone as before. Nothing is guessed: a wrong join would
//! put the text of one cell on another. An element without an id is known to
//! its app by its place alone, so the one at a place in the answer is also
//! the one that answers for that place when it is asked alone.

use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
    UIA_NamePropertyId, UIA_PROPERTY_ID,
};
use windows::core::Result;

use super::held::{self, Held, Holdings};
use crate::cache;

/// What the request for what the elements hold fetches beside
/// `held::PROPERTIES`, to tell one element without an id from another.
pub(super) const PROPERTIES: [UIA_PROPERTY_ID; 2] = [UIA_ControlTypePropertyId, UIA_NamePropertyId];

/// What the join reads of one element, of the tree or of the answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Part {
    pub id: Option<Vec<i32>>,
    /// Its control type, its name, and whether it has the Value pattern and
    /// the RangeValue pattern.
    pub kind: (i32, String, bool, bool),
    /// In the tree: whether it is a password field.
    pub password: bool,
    /// In the tree: whether the answer lists it. In the answer: true.
    pub listed: bool,
    /// In the answer: what it holds.
    pub held: Held,
    pub below: Vec<Self>,
}

/// What was joined to an element of the tree, and to each below it in the
/// order of the tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Joined {
    /// What it holds. None for one with a runtime id, which is joined by
    /// that, and for one that nothing was joined to.
    pub held: Option<Held>,
    pub below: Vec<Self>,
}

/// To an element that nothing was joined to or below.
static NOTHING: Joined = Joined {
    held: None,
    below: Vec::new(),
};

impl Joined {
    /// Nothing joined to `tree` or below it.
    fn like(tree: &Part) -> Self {
        Self {
            held: None,
            below: tree.below.iter().map(Self::like).collect(),
        }
    }

    /// What was joined to the element at the place `at` below this one.
    pub(super) fn at(&self, at: usize) -> &Self {
        self.below.get(at).unwrap_or(&NOTHING)
    }

    /// For the elements below one whose places are not those of the tree.
    pub(super) const fn nothing() -> &'static Self {
        &NOTHING
    }
}

/// What the `values` of a window, the answer for what its elements hold,
/// have for the elements of its `tree` that have no runtime id: the rule is
/// the module's.
pub(super) fn join(tree: &Part, values: &Part) -> Joined {
    let mut joined = Joined::like(tree);
    if same(tree, values) {
        below(tree, values, &mut joined);
    }
    joined
}

/// Joins what is below `values` to what is below `tree`, which are one
/// element, or nothing of it.
fn below(tree: &Part, values: &Part, joined: &mut Joined) {
    let (mut nearest, mut secret) = (Vec::new(), false);
    listed(tree, joined, &mut nearest, &mut secret);
    let pairs = || nearest.iter().zip(&values.below);
    let agree =
        nearest.len() == values.below.len() && pairs().all(|((part, _), value)| same(part, value));
    if secret || !agree {
        return;
    }
    for ((part, to), value) in nearest.into_iter().zip(&values.below) {
        if part.id.is_none() {
            to.held = Some(value.held.clone());
        }
        below(part, value, to);
    }
}

/// Puts into `nearest` the elements below `tree` that the answer lists
/// right below it, each with where what it holds goes, and says in `secret`
/// whether a password field was passed on the way.
fn listed<'a>(
    tree: &'a Part,
    joined: &'a mut Joined,
    nearest: &mut Vec<(&'a Part, &'a mut Joined)>,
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

/// Whether an element of the tree and one of the answer are one element.
fn same(part: &Part, value: &Part) -> bool {
    part.id == value.id && (part.id.is_some() || part.kind == value.kind)
}

/// `node` and all below it as the join reads them, from their cache: the
/// tree, or with `values` the answer for what its elements hold.
pub(super) fn part(node: &IUIAutomationElement, values: bool) -> Result<Part> {
    let flag = |property| cache::flag(node, property);
    let control_type = cache::number(node, UIA_ControlTypePropertyId)?;
    let name = cache::text(node, UIA_NamePropertyId)?.unwrap_or_default();
    let valued = flag(UIA_IsValuePatternAvailablePropertyId)?;
    let ranged = flag(UIA_IsRangeValuePatternAvailablePropertyId)?;
    // The answer has no password field, and was not asked which is one.
    let password = !values && flag(UIA_IsPasswordPropertyId)?;
    let below = cache::children(node)?;
    Ok(Part {
        id: cache::runtime_id(node)?,
        kind: (control_type, name, valued, ranged),
        password,
        listed: values || held::listed(UIA_CONTROLTYPE_ID(control_type), valued, password),
        held: if values {
            held::read(node)?
        } else {
            Held::default()
        },
        below: below
            .iter()
            .map(|child| part(child, values))
            .collect::<Result<_>>()?,
    })
}

/// Puts what each element of `values` with a runtime id holds into
/// `holdings`, and says whether one of them has none.
pub(super) fn by_id(values: &Part, holdings: &mut Holdings) -> bool {
    let mut without = values.id.is_none();
    if let Some(id) = &values.id {
        holdings.insert(id.clone(), values.held.clone());
    }
    for value in &values.below {
        without |= by_id(value, holdings);
    }
    without
}
