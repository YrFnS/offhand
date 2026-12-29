//! What `items` calls and what it looks at around a call: the patterns of
//! one element, called directly, and the keyboard and the pointer as Windows
//! reports them.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Accessibility::{
    ExpandCollapseState_Collapsed, IUIAutomationExpandCollapsePattern,
    IUIAutomationLegacyIAccessiblePattern, UIA_ExpandCollapsePatternId, UIA_InvokePatternId,
    UIA_LegacyIAccessiblePatternId, UIA_PATTERN_ID, UIA_SelectionItemPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetCursorPos, GetGUIThreadInfo};
use windows::core::Result;

use crate::uia::{self, Action, Element};

#[derive(Clone, Copy, Debug)]
pub enum Pattern {
    Select,
    Invoke,
    /// Expand on an item that is collapsed, Collapse on any other.
    ExpandCollapse,
    LegacyDefaultAction,
}

pub const PATTERNS: [Pattern; 4] = [
    Pattern::Select,
    Pattern::Invoke,
    Pattern::ExpandCollapse,
    Pattern::LegacyDefaultAction,
];

impl Pattern {
    const fn id(self) -> UIA_PATTERN_ID {
        match self {
            Self::Select => UIA_SelectionItemPatternId,
            Self::Invoke => UIA_InvokePatternId,
            Self::ExpandCollapse => UIA_ExpandCollapsePatternId,
            Self::LegacyDefaultAction => UIA_LegacyIAccessiblePatternId,
        }
    }

    pub fn offered_by(self, element: &Element) -> bool {
        // SAFETY: `element` is a live COM object, which is all the call
        // needs. For a pattern the element lacks it succeeds with nothing
        // returned, which is an error here.
        unsafe { element.GetCurrentPattern(self.id()) }.is_ok()
    }
}

fn folds(of: &Element) -> Result<IUIAutomationExpandCollapsePattern> {
    uia::pattern(of, UIA_ExpandCollapsePatternId)
}

fn legacy(of: &Element) -> Result<IUIAutomationLegacyIAccessiblePattern> {
    uia::pattern(of, UIA_LegacyIAccessiblePatternId)
}

pub fn call(pattern: Pattern, on: &Element) -> Result<()> {
    match pattern {
        Pattern::Select => uia::call(Action::Select, on, ""),
        Pattern::Invoke => uia::call(Action::Invoke, on, ""),
        Pattern::ExpandCollapse => {
            let folds = folds(on)?;
            // SAFETY: `folds` is a live COM object, which is all the calls need.
            unsafe {
                if folds.CurrentExpandCollapseState()? == ExpandCollapseState_Collapsed {
                    folds.Expand()
                } else {
                    folds.Collapse()
                }
            }
        }
        // SAFETY: the pattern is a live COM object, which is all the call needs.
        Pattern::LegacyDefaultAction => unsafe { legacy(on)?.DoDefaultAction() },
    }
}

/// What the element says its default action is, when it says so.
pub fn default_action(of: &Element) -> Option<String> {
    // SAFETY: the pattern is a live COM object, which is all the call needs.
    let action = legacy(of).and_then(|legacy| unsafe { legacy.CurrentDefaultAction() });
    action.ok().map(|action| uia::string(&action))
}

/// What a call can change, as the item reports it now and as `witness`
/// does: the element in which a window of ours says what it saw happen.
pub fn state(item: &Element, witness: Option<&Element>) -> String {
    let or_none = |read: Result<String>| read.unwrap_or_else(|_| "none".to_owned());
    let selected = or_none(uia::state(Action::Select, item));
    // SAFETY: the pattern is a live COM object, which is all the call needs.
    let expanded = folds(item).and_then(|folds| unsafe { folds.CurrentExpandCollapseState() });
    // 0 is collapsed, 1 expanded, 2 expanded in part and 3 a leaf.
    let expanded = or_none(expanded.map(|state| state.0.to_string()));
    let saw = witness.map(|witness| or_none(uia::state(Action::Nothing, witness)));
    format!("selected {selected}, expand state {expanded}, its window saw {saw:?}")
}

/// The active window and the one with the keyboard focus, of the thread
/// whose window is in front.
pub fn keyboard() -> (HWND, HWND) {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the pointer is to `info`, which says its own size. A call
    // that fails leaves both handles null.
    _ = unsafe { GetGUIThreadInfo(0, &raw mut info) };
    (info.hwndActive, info.hwndFocus)
}

pub fn pointer() -> (i32, i32) {
    let mut at = POINT::default();
    // SAFETY: the pointer is to `at`, which the call fills.
    _ = unsafe { GetCursorPos(&raw mut at) };
    (at.x, at.y)
}
