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
//! texts are not listed. A row with anything else in it, such as the field
//! its name is edited in or a text that is a password, keeps all that is in
//! it.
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
use std::time::Duration;

use offhand_core::perception::BETWEEN_COLUMNS;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement,
    TreeScope_Subtree, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_FrameworkIdPropertyId,
    UIA_IsPasswordPropertyId, UIA_NamePropertyId, UIA_NativeWindowHandlePropertyId,
    UIA_PROPERTY_ID, UIA_TextControlTypeId,
};
use windows::core::Result;

use super::held::{Held, ROWS};
use crate::cache;
use crate::classic::{Column, Control};
use crate::mapping::{Properties, SYSTEM_CONTROLS};

/// What `told` reads of a row and of what is below it.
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

/// A request for a row with what is below it, as `told` reads it. No value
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

/// What `node` holds and the elements below it to list, from its cache,
/// which holds `PROPERTIES` and what is below it. `held` is what the query
/// for it answered, and `list` the row's list. The columns of a row become
/// what it holds.
pub(super) fn told(
    node: &IUIAutomationElement,
    properties: &Properties,
    held: Option<Held>,
    list: &List,
) -> Result<(Option<Held>, Vec<IUIAutomationElement>)> {
    let below = cache::children(node)?;
    if below.is_empty() || !may_be_below(node, properties)? {
        return Ok((held, below));
    }
    let (mut texts, mut secret) = (Vec::new(), false);
    for child in &below {
        let is_text = cache::number(child, UIA_ControlTypePropertyId)? == UIA_TextControlTypeId.0;
        secret |= cache::flag(child, UIA_IsPasswordPropertyId)?;
        if is_text && !secret && cache::children(child)?.is_empty() {
            texts.push(cache::text(child, UIA_NamePropertyId)?.unwrap_or_default());
        }
    }
    if secret || texts.len() < below.len() {
        return Ok((held.map(|held| beside(held, secret)), below));
    }
    let name = cache::text(node, UIA_NamePropertyId)?.unwrap_or_default();
    let columns = list.columns(texts.len());
    let held = Held {
        described: Some(joined(&name, texts, columns)),
        ..held.unwrap_or_default()
    };
    Ok((Some(held), Vec::new()))
}

/// What a row that keeps what is in it holds. Its description says the text
/// of every column, so with a `secret` among them it is left out.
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
