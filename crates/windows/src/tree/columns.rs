//! The columns of a row of the system's own list view, told as what the row
//! holds and not as elements of their own.
//!
//! UI Automation gives such a row in report mode one text for each column,
//! and that of the app's first column repeats the row's name (read from
//! System Information on Windows 11, class `SysListView32`: the row "System
//! Type" holds the texts "System Type" and "x64-based PC"). None of them
//! takes a command its row does not, and listed one by one they made a list
//! of two columns three times as many lines. So the row's value is the text
//! of the other columns, as a person sees them from left to right, and the
//! texts are not listed. Anything else in a row, such as the field its name
//! is edited in or a text that is a password, is.
//!
//! Those texts are most of what a list has: 300 rows of six columns took a
//! read of the window from 0.8 s to 2 s, all in one request, which an app
//! has `limits.request_millis` for. So the request for the tree leaves out
//! those off screen (`off_screen`), and each row is then asked for its own,
//! those on screen first, for as long as one request may take. A row that it
//! did not come to, or that is not to be told from another one in a list that
//! changed meanwhile (`moved`), says so (`State::columns_unread`).
//!
//! The texts come in the order on screen, also after a person dragged the
//! columns into another, and one of a column that is hidden, which is one
//! without width, comes with them (Windows 11, on a plain Win32 list and on
//! one of Windows Forms). Its rectangle is empty, but so is that of a column
//! that is scrolled out of sight and of every column of a row below the
//! fold. So the list itself is asked which are hidden (`Control::columns`).
//!
//! Which element is such a row is told from its control type and its
//! framework, never from the name of an app. Where UI Automation reads a
//! list through MSAA instead, a row has no such texts, and its description
//! holds them (see `held`).

use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use offhand_core::perception::BETWEEN_COLUMNS;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition,
    IUIAutomationElement, TreeScope_Subtree, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
    UIA_E_ELEMENTNOTAVAILABLE, UIA_FrameworkIdPropertyId, UIA_GridColumnCountPropertyId,
    UIA_IsGridItemPatternAvailablePropertyId, UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId,
    UIA_NamePropertyId, UIA_NativeWindowHandlePropertyId, UIA_PROPERTY_ID, UIA_TextControlTypeId,
};
use windows::core::{Error, HRESULT, Result};

use super::held::{self, Held, Holdings, ROWS};
use super::moved::{Asked, whose};
use super::{TreeReader, left_out, properties};
use crate::cache;
use crate::classic::{Column, Control};
use crate::mapping::{Properties, SYSTEM_CONTROLS};

/// What `of_row` reads of a row and of what is below it.
const PROPERTIES: [UIA_PROPERTY_ID; 4] = [
    UIA_ControlTypePropertyId,
    UIA_FrameworkIdPropertyId,
    UIA_IsPasswordPropertyId,
    UIA_NamePropertyId,
];

/// The `FrameworkId` of the system's list view, and of the one Windows
/// Forms makes of it.
const LISTS: [&str; 2] = [SYSTEM_CONTROLS, "WinForm"];

/// The nearest window above a row, which is its list when the row is one of
/// the system's list views. It is asked for its columns once, by the first
/// row that has any.
pub(super) struct List {
    window: HWND,
    wait: Duration,
    columns: OnceCell<Vec<Column>>,
}

impl List {
    /// `wait` is how long the app may take over each message.
    pub(super) const fn new(window: HWND, wait: Duration) -> Self {
        Self {
            window,
            wait,
            columns: OnceCell::new(),
        }
    }

    /// What `node` is for the elements below it, from its cache. None when
    /// it is no window, and `self` is still the nearest.
    pub(super) fn below(&self, node: &IUIAutomationElement) -> Result<Option<Self>> {
        let window = cache::number(node, UIA_NativeWindowHandlePropertyId)?;
        Ok((window != 0).then(|| Self::new(HWND(window as isize as *mut _), self.wait)))
    }

    /// The `count` columns of the list. None when it does not say, or says
    /// it has another number of them.
    fn columns(&self, count: usize) -> &[Column] {
        self.columns.get_or_init(|| {
            let columns = Control::new(self.window, self.wait).columns(count);
            columns.unwrap_or_default()
        })
    }
}

/// Matches a column of a row that is off screen. A password is none, so that
/// the tree has it as the password it is.
pub(super) fn off_screen(automation: &IUIAutomation2) -> Result<IUIAutomationCondition> {
    let is = |property, wanted: VARIANT| {
        // SAFETY: `automation` is a live COM object and the variant outlives the call.
        unsafe { automation.CreatePropertyCondition(property, &wanted) }
    };
    let [system, forms] = LISTS.map(|framework| is(UIA_FrameworkIdPropertyId, framework.into()));
    // SAFETY: all three are live COM objects, which is all the call needs.
    let framework = unsafe { automation.CreateOrCondition(&system?, &forms?) }?;
    let mut column = is(UIA_ControlTypePropertyId, UIA_TextControlTypeId.0.into())?;
    for also in [
        is(UIA_IsGridItemPatternAvailablePropertyId, true.into())?,
        framework,
        is(UIA_IsOffscreenPropertyId, true.into())?,
        is(UIA_IsPasswordPropertyId, false.into())?,
    ] {
        // SAFETY: all three are live COM objects, which is all the call needs.
        column = unsafe { automation.CreateAndCondition(&column, &also) }?;
    }
    Ok(column)
}

/// A request for a row with what is below it, as `of_row` reads it. No value
/// is asked for: something in a row can be a password field.
pub(super) fn request(automation: &IUIAutomation2) -> Result<IUIAutomationCacheRequest> {
    let request = cache::request(automation, &PROPERTIES, AutomationElementMode_None)?;
    // SAFETY: `automation` is a live COM object, which is all the call needs.
    let control_view = unsafe { automation.ControlViewCondition() }?;
    // SAFETY: both are live COM objects, which is all the call needs.
    unsafe { request.SetTreeFilter(&control_view) }?;
    // SAFETY: `request` is a live COM object, which is all the call needs.
    unsafe { request.SetTreeScope(TreeScope_Subtree) }?;
    Ok(request)
}

/// Whether `node` is a row whose columns may be texts below it: a row of
/// the system's own controls that has no value of its own and is in no
/// password field. From its cache.
pub(super) fn may_be_below(node: &IUIAutomationElement, properties: &Properties) -> Result<bool> {
    let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
    if properties.password || properties.value_read_only.is_some() || !ROWS.contains(&control_type)
    {
        return Ok(false);
    }
    let framework = cache::text(node, UIA_FrameworkIdPropertyId)?;
    Ok(LISTS.contains(&framework.as_deref().unwrap_or_default()))
}

/// Whether `node`, something in a row, is one of its columns, from its cache.
fn is_column(node: &IUIAutomationElement) -> Result<bool> {
    let is_text = cache::number(node, UIA_ControlTypePropertyId)? == UIA_TextControlTypeId.0;
    Ok(is_text && cache::children(node)?.is_empty())
}

/// Leaves of what is in a row what is not told as its value.
pub(super) fn leave_out(below: &mut Vec<IUIAutomationElement>) -> Result<()> {
    let told = |node: &IUIAutomationElement| {
        Result::Ok(is_column(node)? && !cache::flag(node, UIA_IsPasswordPropertyId)?)
    };
    let told: Vec<bool> = below.iter().map(told).collect::<Result<_>>()?;
    let mut told = told.into_iter();
    below.retain(|_| told.next() != Some(true));
    Ok(())
}

/// The name of the row `node` of `list` and what it holds, from one request
/// to its app, which is `request`. The name is another one than in the cache
/// of `node` when another row is at its place by now (see `moved`). `held`
/// gives what the query for it answers, which is what it holds when no column
/// is a text in it. A column that is a password is told as an empty one.
pub(super) fn of_row(
    node: &IUIAutomationElement,
    held: impl FnOnce() -> Result<Held>,
    request: &IUIAutomationCacheRequest,
    list: &List,
) -> Result<(String, Held)> {
    // SAFETY: both are live COM objects, which is all the call needs.
    let row = unsafe { node.BuildUpdatedCache(request) }?;
    let (mut texts, mut secret) = (Vec::new(), false);
    for child in cache::children(&row)? {
        let hides = cache::flag(&child, UIA_IsPasswordPropertyId)?;
        secret |= hides;
        if is_column(&child)? {
            let text = (!hides).then(|| cache::text(&child, UIA_NamePropertyId));
            texts.push(text.transpose()?.flatten().unwrap_or_default());
        }
    }
    let name = named(&row)?;
    if texts.is_empty() {
        let held = beside(held()?, secret);
        // It is no part of the answer that has the name.
        if held != Held::default() && name != named(node)? {
            return Err(gone());
        }
        return Ok((name, held));
    }
    let columns = list.columns(texts.len());
    let held = Held {
        described: Some(joined(&name, texts, columns)),
        value: None,
    };
    Ok((name, held))
}

/// The name of `row`, from its cache.
pub(super) fn named(row: &IUIAutomationElement) -> Result<String> {
    Ok(cache::text(row, UIA_NamePropertyId)?.unwrap_or_default())
}

/// What the app answers for an element that is no longer there.
pub(super) fn gone() -> Error {
    HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into()
}

/// The rows of a window whose columns are texts in them, by runtime id, each
/// with what it holds. None for one whose columns were not read.
pub(super) type Rows = HashMap<Vec<i32>, Option<Held>>;

/// What the elements of a window are asked for after its tree is read.
#[derive(Default)]
pub(super) struct ToAsk {
    /// The rows whose columns may be texts, each with whether it is on screen.
    rows: Vec<(bool, Row)>,
    /// The other elements that may hold something (`held::asked`).
    others: Vec<IUIAutomationElement>,
    /// Whether anything is inside a password field. The OS marks the field
    /// alone, so one request for all would ask what its parts hold too.
    pub(super) in_password: bool,
}

/// A row to ask for its columns.
struct Row {
    node: IUIAutomationElement,
    id: Vec<i32>,
    list: Rc<List>,
}

impl TreeReader {
    /// What there is to ask of `tree`, the whole tree of the window `hwnd`,
    /// but for what is in the windows `skip` names: no request to its app.
    pub(super) fn to_ask(
        &self,
        hwnd: HWND,
        tree: &IUIAutomationElement,
        skip: &[HWND],
    ) -> Result<ToAsk> {
        let mut ask = ToAsk::default();
        let list = Rc::new(List::new(hwnd, self.timeout));
        gather(tree, (skip, &list, false, false), &mut ask)?;
        Ok(ask)
    }

    /// What the elements of `window` hold: one request for all of them. It
    /// passes every column of every row, so where such rows are most of what
    /// is to `ask`, or anything is in a password field, each other element is
    /// asked alone, and `columns` asks the rows.
    pub(super) fn holdings(
        &self,
        (hwnd, window): (HWND, &IUIAutomationElement),
        tree: &IUIAutomationElement,
        ask: &ToAsk,
    ) -> Result<Holdings> {
        let mut others = Vec::new();
        for node in &ask.others {
            others.extend(cache::runtime_id(node)?.map(|id| (id, node)));
        }
        let read = |node: &&IUIAutomationElement| match self.held(node) {
            // It went since the tree was read.
            Err(gone) if gone.code() == HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32) => Ok(None),
            held => held,
        };
        if ask.in_password || ask.rows.len() > ask.others.len() {
            return held::fill(Holdings::new(), others, || true, read);
        }
        let all = || held::of_window(window, tree, &self.holdings_request);
        let holdings = self.for_long(hwnd, all)?;
        // One that the request said nothing of, as a closed list of Windows
        // Forms, says it when it is asked alone, as it is after a line.
        let end = Instant::now() + self.timeout;
        held::fill(holdings, others, || Instant::now() < end, read)
    }

    /// Reads the columns of the rows to `ask`: one request for each, of
    /// which the last starts before `timeout` is over. `holdings` is what
    /// the elements hold otherwise.
    pub(super) fn columns(&self, ask: ToAsk, holdings: &Holdings) -> Result<Rows> {
        if ask.rows.is_empty() {
            return Ok(Rows::new());
        }
        let request = request(&self.automation)?;
        let read = |row: &Row| {
            let held = || match holdings.get(&row.id) {
                Some(held) => Ok(held.clone()),
                None => Ok(self.held(&row.node)?.unwrap_or_default()),
            };
            of_row(&row.node, held, &request, &row.list).ok()
        };
        let end = Instant::now() + self.timeout;
        let read = shown_first(ask.rows, || Instant::now() < end, read);
        let (mut ids, mut rows) = (Vec::new(), Vec::new());
        for (row, answer) in read {
            let name = named(&row.node)?;
            ids.push(row.id);
            rows.push(Asked {
                list: row.list.window.0,
                name,
                answer,
            });
        }
        Ok(ids.into_iter().zip(whose(&rows)).collect())
    }
}

/// Puts what there is to ask of `node` and below it into `ask`, from their
/// cache. `list` is the nearest window above, `grid` whether something above
/// has several columns, and `hides` whether `node` is in a password field.
fn gather(
    node: &IUIAutomationElement,
    (skip, list, grid, hides): (&[HWND], &Rc<List>, bool, bool),
    ask: &mut ToAsk,
) -> Result<()> {
    ask.in_password |= hides;
    let below = cache::children(node)?;
    let control_type = UIA_CONTROLTYPE_ID(cache::number(node, UIA_ControlTypePropertyId)?);
    let mut properties = properties(node)?;
    properties.password |= hides;
    if held::asked(control_type, &properties) {
        let mut has_columns = grid;
        for child in &below {
            has_columns |= is_column(child)?;
        }
        if has_columns
            && may_be_below(node, &properties)?
            && let Some(id) = cache::runtime_id(node)?
        {
            let (node, list) = (node.clone(), Rc::clone(list));
            let shown = !cache::flag(&node, UIA_IsOffscreenPropertyId)?;
            ask.rows.push((shown, Row { node, id, list }));
        } else {
            ask.others.push(node.clone());
        }
    }
    let own = list.below(node)?.map(Rc::new);
    let list = own.as_ref().unwrap_or(list);
    let grid = grid || cache::number(node, UIA_GridColumnCountPropertyId)? > 1;
    for child in below.iter().filter(|child| !left_out(child, skip)) {
        gather(child, (skip, list, grid, properties.password), ask)?;
    }
    Ok(())
}

/// Each of `rows` with what `read` gives of it, those on screen first, for
/// as long as `in_time` holds. None for one it did not come to, and for one
/// that `read` fails for, as one that is gone by now.
pub(super) fn shown_first<T, H>(
    rows: Vec<(bool, T)>,
    in_time: impl Fn() -> bool,
    read: impl Fn(&T) -> Option<H>,
) -> Vec<(T, Option<H>)> {
    let (shown, others): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(shown, _)| *shown);
    let read = |(_, row)| {
        let held = in_time().then(|| read(&row)).flatten();
        (row, held)
    };
    shown.into_iter().chain(others).map(read).collect()
}

/// What a row holds whose columns are no texts in it. Its description says
/// the text of every column, so with a `secret` among them it is left out.
pub(super) fn beside(held: Held, secret: bool) -> Held {
    let described = held.described.filter(|_| !secret);
    Held { described, ..held }
}

/// `texts` in one line, without the one that is the row's `name`, without
/// those of the `columns` that are hidden, and without the empty ones that
/// end the row. An empty one between two others stays, so that each keeps
/// its place under the header. All stay when `columns` are not known, and
/// the first that reads as the name is then taken for it.
pub(super) fn joined(name: &str, mut texts: Vec<String>, columns: &[Column]) -> String {
    if columns.len() == texts.len() {
        let mut columns = columns.iter();
        texts.retain(|text| {
            let is = |column: &Column| column.hidden || (column.first && text == name);
            !columns.next().is_some_and(is)
        });
    } else if let Some(at) = texts.iter().position(|text| text == name) {
        texts.remove(at);
    }
    while texts.last().is_some_and(String::is_empty) {
        texts.pop();
    }
    texts.join(BETWEEN_COLUMNS)
}
