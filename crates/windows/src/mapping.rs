//! UI Automation facts mapped onto core's role, state, capabilities and
//! bounds. Nothing here calls the OS.

use std::path::Path;

use offhand_core::perception::{Bounds, Capabilities, Role, State};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::{
    ExpandCollapseState, ExpandCollapseState_Collapsed, ExpandCollapseState_Expanded,
    ExpandCollapseState_LeafNode, ToggleState, ToggleState_Off, ToggleState_On,
    UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId, UIA_DataGridControlTypeId, UIA_DataItemControlTypeId,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_GroupControlTypeId,
    UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId, UIA_ListControlTypeId,
    UIA_ListItemControlTypeId, UIA_MenuBarControlTypeId, UIA_MenuControlTypeId,
    UIA_MenuItemControlTypeId, UIA_PaneControlTypeId, UIA_RadioButtonControlTypeId,
    UIA_SliderControlTypeId, UIA_SplitButtonControlTypeId, UIA_TabItemControlTypeId,
    UIA_TableControlTypeId, UIA_TextControlTypeId, UIA_TreeItemControlTypeId,
    UIA_WindowControlTypeId,
};

/// The properties of one element that decide its state and capabilities.
/// A pattern's own property is `None` when the element lacks the pattern.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Properties {
    pub enabled: bool,
    pub has_keyboard_focus: bool,
    pub keyboard_focusable: bool,
    pub password: bool,
    /// The Invoke pattern is available.
    pub invoke: bool,
    /// Toggle pattern: its state.
    pub toggle: Option<ToggleState>,
    /// ExpandCollapse pattern: its state.
    pub expand_collapse: Option<ExpandCollapseState>,
    /// SelectionItem pattern: whether the element is selected.
    pub selected: Option<bool>,
    /// Value pattern: whether the value is read-only.
    pub value_read_only: Option<bool>,
    /// It holds a number and no other value (`range::is_one`).
    pub range: bool,
    pub setting: Setting,
    /// The Scroll pattern is available and can scroll along an axis.
    pub scrollable: bool,
    /// How far down it is scrolled (`percent`), when it scrolls that way.
    pub scrolled: Option<u8>,
    /// Its Invoke leaves a window that is not in front where it is
    /// (`pressed_behind`).
    pub pressed_behind: bool,
}

/// What setting the value of an element does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Setting {
    /// Nothing: it holds no value, or none that its app lets be set.
    #[default]
    Nothing,
    /// The app takes the text as the value.
    Text,
    /// The element is a slider of a web page. One the browser made takes
    /// the value; one the page made of other elements does not, and the
    /// call succeeds all the same (`platform::choose`).
    Slider,
    /// The element takes a number inside the range it says (`range`).
    Range,
    /// The element is a date picker, which takes a date, a time or both
    /// (`dates`).
    Date,
    /// The element is a closed list, and the option of that name is chosen
    /// (`platform::choose`).
    Option,
    /// The element is a combo box of an app that is no browser. An option of
    /// that name is chosen and its app told (`classic`); one that can be
    /// typed in takes any other text as well.
    OptionOrText,
    /// The element is a list with more rows than it shows, and the row of
    /// that name is brought on screen and chosen (`platform::reach`).
    Row,
    /// The element is a field of a web page for a date or a time, whose
    /// parts are given their numbers (`platform::choose::date`).
    PageDate,
}

impl Setting {
    /// The same, but for an element that no other pattern sets and whose
    /// range is `read_only` or not; None is one with no such range.
    pub(crate) fn or_range(self, read_only: Option<bool>) -> Self {
        if self == Self::Nothing && read_only == Some(false) {
            Self::Range
        } else {
            self
        }
    }

    /// The same, but for an element whose value cannot be set and that
    /// `finds_rows`: it goes on under what it shows, and its app finds a
    /// row by its name (the ItemContainer pattern).
    pub(crate) fn or_row(self, finds_rows: bool) -> Self {
        if finds_rows && self == Self::Nothing {
            Self::Row
        } else {
            self
        }
    }

    /// The same, but for a field for a date that has no `parts` to give a
    /// number to: only these tell it from what else a page makes.
    pub(crate) fn or_no_parts(self, parts: impl FnOnce() -> bool) -> Self {
        if self == Self::PageDate && !parts() {
            Self::Nothing
        } else {
            self
        }
    }
}

/// The `FrameworkId` of what a Chromium-family browser draws.
pub(crate) const CHROMIUM: &str = "Chrome";

/// The `FrameworkId` of what Firefox draws, its own frame and a page alike.
pub(crate) const GECKO: &str = "Gecko";

/// What setting the value of an element does. `read_only` is what its Value
/// pattern says, None without one, and `text` whether it offers the Text
/// pattern.
///
/// Chromium says of nearly every control of a page that its value can be
/// written, answers a call that sets it with success, and does nothing.
/// Edge 159 took a value for what offers the Text pattern (a text field, a
/// number, a combo box that can be typed in, the address bar) and for a
/// slider of its own, and for none of these: a radio button, a check box, a
/// switch, a list, a colour, a date, a time and the parts of the last two.
/// Nor did it for a closed list, a `select` of the page, whose options can
/// be chosen, but the parts of a date and a time take keys. A field for a
/// date is an edit field to UI Automation, and one for a time a group.
///
/// Firefox says of a link too that its value can be written, and answers with
/// success. A `select` of its page takes no value, and its options can be chosen.
pub(crate) fn setting(
    control_type: UIA_CONTROLTYPE_ID,
    framework: &str,
    read_only: Option<bool>,
    text: bool,
) -> Setting {
    let link_of_firefox = framework == GECKO && control_type == UIA_HyperlinkControlTypeId;
    if read_only != Some(false) || link_of_firefox {
        Setting::Nothing
    } else if framework == GECKO && control_type == UIA_ComboBoxControlTypeId && !text {
        Setting::Option
    } else if framework != CHROMIUM && control_type == UIA_ComboBoxControlTypeId {
        Setting::OptionOrText
    } else if framework != CHROMIUM || text {
        Setting::Text
    } else if control_type == UIA_SliderControlTypeId {
        Setting::Slider
    } else if control_type == UIA_ComboBoxControlTypeId {
        Setting::Option
    } else if [UIA_EditControlTypeId, UIA_GroupControlTypeId].contains(&control_type) {
        Setting::PageDate
    } else {
        Setting::Nothing
    }
}

/// The control types core has a role for.
const ROLES: [(UIA_CONTROLTYPE_ID, Role); 24] = [
    (UIA_ButtonControlTypeId, Role::Button),
    (UIA_SplitButtonControlTypeId, Role::Button),
    (UIA_HyperlinkControlTypeId, Role::Link),
    (UIA_EditControlTypeId, Role::TextField),
    (UIA_CheckBoxControlTypeId, Role::CheckBox),
    (UIA_RadioButtonControlTypeId, Role::RadioButton),
    (UIA_ComboBoxControlTypeId, Role::ComboBox),
    (UIA_ListControlTypeId, Role::List),
    (UIA_ListItemControlTypeId, Role::ListItem),
    (UIA_DataItemControlTypeId, Role::ListItem),
    (UIA_TableControlTypeId, Role::Table),
    (UIA_DataGridControlTypeId, Role::Table),
    (UIA_MenuControlTypeId, Role::Menu),
    (UIA_MenuBarControlTypeId, Role::Menu),
    (UIA_MenuItemControlTypeId, Role::MenuItem),
    (UIA_TabItemControlTypeId, Role::Tab),
    (UIA_TreeItemControlTypeId, Role::TreeItem),
    (UIA_SliderControlTypeId, Role::Slider),
    (UIA_WindowControlTypeId, Role::Window),
    (UIA_GroupControlTypeId, Role::Group),
    (UIA_PaneControlTypeId, Role::Group),
    (UIA_TextControlTypeId, Role::Text),
    (UIA_ImageControlTypeId, Role::Image),
    (UIA_DocumentControlTypeId, Role::Document),
];

/// The role for a control type. A type core has no role for, or one newer
/// than `ROLES`, is `Other`.
pub(crate) fn role(control_type: UIA_CONTROLTYPE_ID) -> Role {
    ROLES
        .iter()
        .find(|(known, _)| *known == control_type)
        .map_or(Role::Other, |(_, role)| *role)
}

/// The role of the element `name` that a web page calls `aria`, or that is
/// in no page. A browser has no control type for a heading and makes it a text or
/// a group. What it makes anything else keeps the role of that: a page's word
/// takes no field from the rules for one, and no number (`Role::Heading`).
pub(crate) fn role_in_page(
    control_type: UIA_CONTROLTYPE_ID,
    (aria, name): (Option<&str>, &str),
) -> Role {
    let role = role(control_type);
    let words = name.contains(char::is_alphabetic);
    if aria == Some("heading") && words && matches!(role, Role::Text | Role::Group) {
        Role::Heading
    } else {
        role
    }
}

pub(crate) fn state(properties: &Properties) -> State {
    State {
        enabled: properties.enabled,
        focused: properties.has_keyboard_focus,
        password: properties.password,
        // `tree` says so of a window whose web page did not come.
        page_unread: false,
        // A browser gives its page to whoever asks for it.
        page_withheld: false,
        // One request reads the tree, with no count that ends it.
        elements_unread: false,
        checked: properties.toggle.and_then(checked),
        expanded: properties.expand_collapse.and_then(expanded),
        selected: properties.selected,
        scrolled: properties.scrolled,
        // `tree` says so of a row whose columns it did not come to.
        columns_unread: false,
        // `tree` says so of a list, once it has its rows (`unloaded`), and
        // of a text, once it has what the element holds (`held`).
        rows_unread: false,
        text_unread: false,
    }
}

/// How far down an element is scrolled, from what its Scroll pattern says:
/// 0 only at the top and 100 only at the end, so that neither is said of a
/// list that goes on that way. None for a number that is no percentage, as
/// the -1 of an element that does not scroll.
pub(crate) fn percent(down: f64) -> Option<u8> {
    // The app divided to get the number, so its end may be just short.
    const END: f64 = 100.0 - 1e-6;
    if !(0.0..=100.0).contains(&down) {
        None
    } else if down == 0.0 {
        Some(0)
    } else if down >= END {
        Some(100)
    } else {
        Some(down.round().clamp(1.0, 99.0) as u8)
    }
}

/// None for a box in its third, mixed state, which is neither.
fn checked(state: ToggleState) -> Option<bool> {
    if state == ToggleState_On {
        Some(true)
    } else if state == ToggleState_Off {
        Some(false)
    } else {
        None
    }
}

/// Whether an element's value may be asked for and kept: it has one, and
/// it is neither a password field nor inside one.
pub(crate) fn value_may_be_read(properties: &Properties) -> bool {
    !properties.password && (properties.value_read_only.is_some() || properties.range)
}

/// The `FrameworkId` of the system's own window controls, rich-edit fields
/// among them (read from the field of Character Map, class `RICHEDIT50W`).
pub(crate) const SYSTEM_CONTROLS: &str = "Win32";

/// The `FrameworkId` that the items of Windows Forms name on .NET.
pub(crate) const FORMS: &str = "WinForm";

/// The elements that offer SelectionItem too and whose Invoke may all the
/// same be called in a window that is not in front (`act::may_act`), by
/// `FrameworkId` and control type. A pair is here only once its Invoke was
/// measured behind another window to leave the window in front, the
/// keyboard and the pointer as they were and to do what a press does: the
/// tree item and the list item of Windows Forms on .NET, and the list item
/// of a page in Edge, on GitHub's Windows Server runner. The list items of
/// Windows Forms on .NET Framework and of a Win32 list box name no
/// framework there, as the item of Character Map that comes forward does
/// not: those stay refused. `tests/foreground/items` calls each pair 10
/// times and fails when one does not leave all three alone, or was not
/// measured.
pub const PRESSED_BEHIND: [(&str, UIA_CONTROLTYPE_ID); 3] = [
    (FORMS, UIA_TreeItemControlTypeId),
    (FORMS, UIA_ListItemControlTypeId),
    (CHROMIUM, UIA_ListItemControlTypeId),
];

/// Whether an element is one of `PRESSED_BEHIND`. One that names no
/// framework, or one not measured, is not.
pub(crate) fn pressed_behind(framework: &str, control_type: UIA_CONTROLTYPE_ID) -> bool {
    PRESSED_BEHIND.contains(&(framework, control_type))
}

/// A value as its content. A rich-edit field answers the Value pattern
/// with its whole story, and every story ends in a paragraph mark, one
/// carriage return, that no edit removes: an empty field reads `\r`. That
/// mark is not content, so the one carriage return that ends the value of
/// a text field or document among the system's controls is left out. Line
/// breaks inside the value stay. A value that truly ends in a line break
/// keeps it: a rich-edit field reads `a\r\r` then, which is `a\r`, and the
/// `\r\n` a standard edit field ends a line with is no lone carriage
/// return. A field of another framework holds no such mark and is kept
/// whole.
pub(crate) fn content(control_type: UIA_CONTROLTYPE_ID, framework: &str, value: String) -> String {
    let text = control_type == UIA_EditControlTypeId || control_type == UIA_DocumentControlTypeId;
    match value.strip_suffix('\r') {
        Some(content) if text && framework == SYSTEM_CONTROLS => content.to_owned(),
        Some(_) | None => value,
    }
}

/// None for a leaf node, which has nothing to expand, and for an element
/// that is partly expanded, which is neither.
fn expanded(state: ExpandCollapseState) -> Option<bool> {
    if state == ExpandCollapseState_Expanded {
        Some(true)
    } else if state == ExpandCollapseState_Collapsed {
        Some(false)
    } else {
        None
    }
}

pub(crate) fn capabilities(properties: &Properties) -> Capabilities {
    Capabilities {
        press: properties.invoke || properties.toggle.is_some() || properties.selected.is_some(),
        focus: properties.keyboard_focusable,
        set_value: properties.setting != Setting::Nothing,
        chosen: matches!(properties.setting, Setting::Option | Setting::Row),
        option_or_text: properties.setting == Setting::OptionOrText,
        // UI Automation writes a browser's fields too (`setting`), and no
        // field was met that says it takes typing alone.
        typed: false,
        scroll: properties.scrollable,
        toggle: properties.toggle.is_some(),
        // A leaf node has the pattern and nothing to expand.
        expand: (properties.expand_collapse)
            .is_some_and(|state| state != ExpandCollapseState_LeafNode),
        select: properties.selected.is_some(),
    }
}

/// The rectangle as bounds, or None when it covers no pixel: UI Automation
/// reports an element with no place on screen as an empty rectangle.
pub(crate) fn bounds(rect: RECT) -> Option<Bounds> {
    let width = u32::try_from(rect.right.checked_sub(rect.left)?).ok()?;
    let height = u32::try_from(rect.bottom.checked_sub(rect.top)?).ok()?;
    (width > 0 && height > 0).then_some(Bounds {
        x: rect.left,
        y: rect.top,
        width,
        height,
    })
}

/// A program's name as a person knows it: the file name of its image path
/// without the extension.
pub(crate) fn app_name(image_path: &str) -> String {
    Path::new(image_path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// True when two image paths end in the same file name, whatever folder
/// each is in. Windows file names ignore case, so this does too.
pub(crate) fn same_program(one: &str, other: &str) -> bool {
    let name = |path: &str| {
        Some(
            Path::new(path)
                .file_name()?
                .to_string_lossy()
                .to_lowercase(),
        )
    };
    name(one).is_some_and(|one| Some(one) == name(other))
}
