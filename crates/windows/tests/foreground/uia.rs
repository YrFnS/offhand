//! UI Automation called directly: the calls `act.rs` makes, without its
//! refusals for a window that is not in front. Only elements of a window a
//! test started are looked for or read.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationCondition, IUIAutomationElement,
    IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern, IUIAutomationScrollPattern,
    IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern, IUIAutomationValuePattern,
    ScrollAmount_NoAmount, ScrollAmount_SmallDecrement, ScrollAmount_SmallIncrement,
    TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_CONTROLTYPE_ID,
    UIA_ControlTypePropertyId, UIA_ExpandCollapsePatternId, UIA_InvokePatternId,
    UIA_NamePropertyId, UIA_PATTERN_ID, UIA_PROPERTY_ID, UIA_ScrollPatternId,
    UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
};
use windows::core::{BSTR, Interface, Result};

pub type Element = IUIAutomationElement;

/// How a test names elements of its own window.
#[derive(Clone, Copy)]
pub enum By {
    /// The element with this `AutomationId`.
    Id(&'static str),
    /// The element of this control type with this name.
    Named(UIA_CONTROLTYPE_ID, &'static str),
    /// Every element of this control type.
    Kind(UIA_CONTROLTYPE_ID),
}

/// What `act.rs` can do to an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// No call: what finding and reading the element do by themselves.
    Nothing,
    Invoke,
    Toggle,
    Select,
    SetValue,
    Scroll,
    Focus,
}

/// COM on this thread, until it is dropped.
struct Com;

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: this balances the `CoInitializeEx` in `Uia::new`, on the
        // same thread: `Uia` holds a COM object, so it cannot move to another.
        unsafe { CoUninitialize() };
    }
}

pub struct Uia {
    // Declared first, so it is released while COM is still initialised.
    automation: IUIAutomation2,
    _com: Com,
}

impl Uia {
    /// UI Automation with `AutoSetFocus` as it comes, on, or with that
    /// setting off, as `TreeReader` makes it, when `auto_set_focus` is
    /// false. While it is on, UI Automation itself sets the focus to an
    /// element before it calls one of the element's patterns.
    pub fn new(auto_set_focus: bool) -> Self {
        // SAFETY: the call takes no pointer and is valid on any thread.
        let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        started.ok().expect("COM starts on a test's thread");
        let com = Com;
        // SAFETY: the class id is a valid GUID and COM is initialised on
        // this thread.
        let automation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) };
        let automation: IUIAutomation2 = automation.expect("UI Automation starts on a desktop");
        if !auto_set_focus {
            // SAFETY: `automation` is a live COM object, which is all the call needs.
            let set = unsafe { automation.SetAutoSetFocus(false) };
            set.expect("AutoSetFocus can be turned off");
        }
        Self {
            automation,
            _com: com,
        }
    }

    /// `AutoSetFocus` as UI Automation reports it now.
    pub fn auto_set_focus(&self) -> bool {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let set = unsafe { self.automation.AutoSetFocus() };
        set.expect("AutoSetFocus can be read").as_bool()
    }

    /// The elements inside `window` that `by` names, or none when the
    /// window cannot be read.
    pub fn all(&self, window: HWND, by: By) -> Vec<Element> {
        let found = || -> Result<Vec<Element>> {
            // SAFETY: `automation` is a live COM object, and a handle that
            // names no window makes the call fail.
            let root = unsafe { self.automation.ElementFromHandle(window) }?;
            let condition = self.condition(by)?;
            // SAFETY: both are live COM objects, which is all the call needs.
            let found = unsafe { root.FindAll(TreeScope_Descendants, &condition) }?;
            // SAFETY: `found` is a live COM object, which is all the call needs.
            let length = unsafe { found.Length() }?;
            // SAFETY: as above, and the index is inside the array.
            let element = |index| unsafe { found.GetElement(index) };
            (0..length).map(element).collect()
        };
        found().unwrap_or_default()
    }

    pub fn first(&self, window: HWND, by: By) -> Option<Element> {
        self.all(window, by).into_iter().next()
    }

    fn condition(&self, by: By) -> Result<IUIAutomationCondition> {
        let property = |id: UIA_PROPERTY_ID, value: VARIANT| {
            // SAFETY: `automation` is a live COM object and the variant
            // outlives the call.
            unsafe { self.automation.CreatePropertyCondition(id, &value) }
        };
        let kind = |kind: UIA_CONTROLTYPE_ID| property(UIA_ControlTypePropertyId, kind.0.into());
        match by {
            By::Id(id) => property(UIA_AutomationIdPropertyId, id.into()),
            By::Kind(wanted) => kind(wanted),
            By::Named(wanted, name) => {
                let name = property(UIA_NamePropertyId, name.into())?;
                // SAFETY: all three are live COM objects, which is all the
                // call needs.
                unsafe { self.automation.CreateAndCondition(&kind(wanted)?, &name) }
            }
        }
    }
}

/// The pattern `id` of `element`, asked of the element's app now.
pub fn pattern<T: Interface>(element: &Element, id: UIA_PATTERN_ID) -> Result<T> {
    // SAFETY: `element` is a live COM object. The call itself asks the
    // pattern for the interface `T` and fails when it has none.
    unsafe { element.GetCurrentPatternAs(id) }
}

fn scroll_percent(of: &Element) -> Result<f64> {
    let scroll: IUIAutomationScrollPattern = pattern(of, UIA_ScrollPatternId)?;
    // SAFETY: `scroll` is a live COM object, which is all the call needs.
    unsafe { scroll.CurrentVerticalScrollPercent() }
}

/// Makes the call `act.rs` makes for `action`. `text` is what `SetValue`
/// sets. A scroll is one small step down, or up from the lower half.
pub fn call(action: Action, on: &Element, text: &str) -> Result<()> {
    match action {
        Action::Nothing => Ok(()),
        Action::Invoke => {
            let invoke: IUIAutomationInvokePattern = pattern(on, UIA_InvokePatternId)?;
            // SAFETY: `invoke` is a live COM object, which is all the call needs.
            unsafe { invoke.Invoke() }
        }
        Action::Toggle => {
            let toggle: IUIAutomationTogglePattern = pattern(on, UIA_TogglePatternId)?;
            // SAFETY: `toggle` is a live COM object, which is all the call needs.
            unsafe { toggle.Toggle() }
        }
        Action::Select => {
            let item: IUIAutomationSelectionItemPattern = pattern(on, UIA_SelectionItemPatternId)?;
            // SAFETY: `item` is a live COM object, which is all the call needs.
            unsafe { item.Select() }
        }
        Action::SetValue => {
            let value: IUIAutomationValuePattern = pattern(on, UIA_ValuePatternId)?;
            // SAFETY: `value` is a live COM object and the string outlives the call.
            unsafe { value.SetValue(&BSTR::from(text)) }
        }
        Action::Scroll => {
            let step = if scroll_percent(on)? > 50.0 {
                ScrollAmount_SmallDecrement
            } else {
                ScrollAmount_SmallIncrement
            };
            let scroll: IUIAutomationScrollPattern = pattern(on, UIA_ScrollPatternId)?;
            // SAFETY: `scroll` is a live COM object, which is all the call needs.
            unsafe { scroll.Scroll(ScrollAmount_NoAmount, step) }
        }
        // SAFETY: `on` is a live COM object, which is all the call needs.
        Action::Focus => unsafe { on.SetFocus() },
    }
}

/// What `action` changes, as `of` reports it now: for `Invoke`, the name
/// and value of the element its button changes.
pub fn state(action: Action, of: &Element) -> Result<String> {
    Ok(match action {
        Action::Nothing | Action::Invoke => {
            // SAFETY: `of` is a live COM object, which is all the call needs.
            let name = string(&unsafe { of.CurrentName() }?);
            format!("{name}|{}", value(of).unwrap_or_default())
        }
        Action::Toggle => {
            let toggle: IUIAutomationTogglePattern = pattern(of, UIA_TogglePatternId)?;
            // SAFETY: `toggle` is a live COM object, which is all the call needs.
            unsafe { toggle.CurrentToggleState() }?.0.to_string()
        }
        Action::Select => {
            let item: IUIAutomationSelectionItemPattern = pattern(of, UIA_SelectionItemPatternId)?;
            // SAFETY: `item` is a live COM object, which is all the call needs.
            unsafe { item.CurrentIsSelected() }?.as_bool().to_string()
        }
        Action::SetValue => value(of)?,
        Action::Scroll => format!("{:.3}", scroll_percent(of)?),
        // SAFETY: `of` is a live COM object, which is all the call needs.
        Action::Focus => unsafe { of.CurrentHasKeyboardFocus() }?
            .as_bool()
            .to_string(),
    })
}

fn value(of: &Element) -> Result<String> {
    let value: IUIAutomationValuePattern = pattern(of, UIA_ValuePatternId)?;
    // SAFETY: `value` is a live COM object, which is all the call needs.
    Ok(string(&unsafe { value.CurrentValue() }?))
}

pub fn string(text: &BSTR) -> String {
    String::from_utf16_lossy(text)
}

/// The element's `FrameworkId` and `ClassName`, as UI Automation reports them.
pub fn made_by(element: &Element) -> String {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    let framework = unsafe { element.CurrentFrameworkId() }.unwrap_or_default();
    // SAFETY: as above.
    let class = unsafe { element.CurrentClassName() }.unwrap_or_default();
    format!(
        "FrameworkId {:?} ClassName {:?}",
        string(&framework),
        string(&class)
    )
}

/// Opens what `element` holds, such as the list of a combo box.
pub fn expand(element: &Element) -> Result<()> {
    let opens: IUIAutomationExpandCollapsePattern = pattern(element, UIA_ExpandCollapsePatternId)?;
    // SAFETY: `opens` is a live COM object, which is all the call needs.
    unsafe { opens.Expand() }
}
