//! UI Automation called directly: the calls `act.rs` makes, without its
//! refusals for a window that is not in front. Only elements of a window a
//! test started are looked for or read.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, ExpandCollapseState_Expanded, IUIAutomation2, IUIAutomationCondition,
    IUIAutomationElement, IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
    IUIAutomationScrollPattern, IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern,
    IUIAutomationValuePattern, ScrollAmount_NoAmount, ScrollAmount_SmallDecrement,
    ScrollAmount_SmallIncrement, TreeScope_Descendants, UIA_AutomationIdPropertyId,
    UIA_CONTROLTYPE_ID, UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId,
    UIA_ExpandCollapsePatternId, UIA_InvokePatternId, UIA_NamePropertyId, UIA_PATTERN_ID,
    UIA_PROPERTY_ID, UIA_ScrollPatternId, UIA_SelectionItemPatternId, UIA_TogglePatternId,
    UIA_ValuePatternId, UiaHasServerSideProvider,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GW_OWNER, GetAncestor, GetClassNameW, GetWindow,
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

    /// Up to `most` elements of `window` as the raw view has them, each as
    /// its depth, control type and name and what made it: what to print
    /// when an element was looked for and not found.
    pub fn census(&self, window: HWND, most: usize) -> Vec<String> {
        let root = self.root(window);
        root.map_or_else(|_| Vec::new(), |root| self.under(root, most))
    }

    /// The element of `window`, or why UI Automation gave none.
    pub fn root(&self, window: HWND) -> Result<Element> {
        // SAFETY: `automation` is a live COM object, and a handle that names
        // no window makes the call fail.
        unsafe { self.automation.ElementFromHandle(window) }
    }

    /// `census` of `root` and what is under it, each with where it is on
    /// the screen: left, top, right and bottom.
    pub fn under(&self, root: Element, most: usize) -> Vec<String> {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let Ok(walker) = (unsafe { self.automation.RawViewWalker() }) else {
            return Vec::new();
        };
        let (mut found, mut next) = (Vec::new(), vec![(0_usize, root)]);
        while let Some((depth, element)) = next.pop().filter(|_| found.len() < most) {
            // SAFETY: `element` is a live COM object, which is all the call needs.
            let kind = unsafe { element.CurrentControlType() }.unwrap_or_default();
            let (kind, name) = (kind.0, name(&element));
            // SAFETY: as above.
            let at = unsafe { element.CurrentBoundingRectangle() }.unwrap_or_default();
            let at = [at.left, at.top, at.right, at.bottom];
            let made_by = made_by(&element);
            found.push(format!("{depth}: {kind} {name:?} {made_by} at {at:?}"));
            // SAFETY: both are live COM objects. The walker fails where
            // there is no child, and no next one.
            let mut child = unsafe { walker.GetFirstChildElement(&element) }.ok();
            while let Some(one) = child {
                // SAFETY: as above.
                child = unsafe { walker.GetNextSiblingElement(&one) }.ok();
                next.push((depth + 1, one));
            }
        }
        found
    }

    /// What is above `element` in the raw view, which `behind` reads too:
    /// whether a combo box is, and the nearest window, with its class,
    /// whether it is `window` or inside it, and whether it answers UI
    /// Automation itself, so that nothing stands in for it. Then whether
    /// Windows names an owner of `window`.
    pub fn above(&self, element: &Element, window: HWND) -> String {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let Ok(walker) = (unsafe { self.automation.RawViewWalker() }) else {
            return "what is above it was not read".to_owned();
        };
        let (mut combo_box, mut nearest) = (false, HWND::default());
        let mut at = element.clone();
        // SAFETY: both are live COM objects. The walker fails above the desktop.
        while let Ok(parent) = unsafe { walker.GetParentElement(&at) } {
            // SAFETY: `parent` is a live COM object, which is all the call needs.
            let kind = unsafe { parent.CurrentControlType() };
            combo_box |= kind.is_ok_and(|kind| kind == UIA_ComboBoxControlTypeId);
            if nearest.is_invalid() {
                // SAFETY: as above.
                nearest = unsafe { parent.CurrentNativeWindowHandle() }.unwrap_or_default();
            }
            at = parent;
        }
        let mut class = [0_u16; 128];
        // SAFETY: the calls take the handle by value, whatever it names,
        // and the buffer is as long as it says.
        let (length, top, own, owned) = unsafe {
            let length = GetClassNameW(nearest, &mut class);
            let top = GetAncestor(nearest, GA_ROOT);
            let own = UiaHasServerSideProvider(nearest).as_bool();
            (length, top, own, GetWindow(window, GW_OWNER).is_ok())
        };
        let class = String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)]);
        format!(
            "above it a combo box: {combo_box}, and nearest a window of class {class:?}, which \
             is the element's window or in it: {}, and answers UI Automation itself: {own}; \
             the element's window has an owner: {owned}",
            top == window
        )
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

pub fn name(of: &Element) -> String {
    // SAFETY: `of` is a live COM object, which is all the call needs.
    string(&unsafe { of.CurrentName() }.unwrap_or_default())
}

/// The element's `FrameworkId` and control type, which `act.rs` tells the
/// elements it lets be pressed behind the window in front by.
pub fn pair(element: &Element) -> (String, UIA_CONTROLTYPE_ID) {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    let framework = unsafe { element.CurrentFrameworkId() }.unwrap_or_default();
    // SAFETY: as above.
    let kind = unsafe { element.CurrentControlType() }.unwrap_or_default();
    (string(&framework), kind)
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

/// Opens what `element` holds, such as the list of a combo box, unless it
/// is open: true when it was asked to.
pub fn expand(element: &Element) -> Result<bool> {
    let opens: IUIAutomationExpandCollapsePattern = pattern(element, UIA_ExpandCollapsePatternId)?;
    // SAFETY: `opens` is a live COM object, which is all the call needs.
    if unsafe { opens.CurrentExpandCollapseState() }? == ExpandCollapseState_Expanded {
        return Ok(false);
    }
    // SAFETY: as above.
    unsafe { opens.Expand() }.map(|()| true)
}
