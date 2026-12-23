//! What kind of control an element is.

/// The role of an element. Platform crates map each OS role onto one of
/// these, so rules key on a role and never on an app's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Button,
    Link,
    TextField,
    CheckBox,
    RadioButton,
    ComboBox,
    List,
    ListItem,
    Menu,
    MenuItem,
    Tab,
    TreeItem,
    Slider,
    Window,
    Dialog,
    Group,
    Text,
    Image,
    Document,
    /// Any role the list above does not name.
    Other,
}

impl Role {
    /// Every role. `parse` reads this list, so a new role is added here as
    /// well as to `word`.
    pub const ALL: [Self; 20] = [
        Self::Button,
        Self::Link,
        Self::TextField,
        Self::CheckBox,
        Self::RadioButton,
        Self::ComboBox,
        Self::List,
        Self::ListItem,
        Self::Menu,
        Self::MenuItem,
        Self::Tab,
        Self::TreeItem,
        Self::Slider,
        Self::Window,
        Self::Dialog,
        Self::Group,
        Self::Text,
        Self::Image,
        Self::Document,
        Self::Other,
    ];

    /// The role's one word: what snapshot text and JSON print, and what a
    /// caller writes to filter by role.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Link => "link",
            Self::TextField => "field",
            Self::CheckBox => "checkbox",
            Self::RadioButton => "radio",
            Self::ComboBox => "combobox",
            Self::List => "list",
            Self::ListItem => "listitem",
            Self::Menu => "menu",
            Self::MenuItem => "menuitem",
            Self::Tab => "tab",
            Self::TreeItem => "treeitem",
            Self::Slider => "slider",
            Self::Window => "window",
            Self::Dialog => "dialog",
            Self::Group => "group",
            Self::Text => "text",
            Self::Image => "image",
            Self::Document => "document",
            Self::Other => "other",
        }
    }

    /// Whether an element of this role is there for the ones inside it, so
    /// that the pointer in its middle is on one of those and not on what its
    /// name says. `Other` is one: a toolbar, a table and a tree have no role
    /// of their own here.
    pub const fn holds_others(self) -> bool {
        match self {
            Self::Window
            | Self::Dialog
            | Self::Document
            | Self::Group
            | Self::List
            | Self::Menu
            | Self::Other => true,
            Self::Button
            | Self::Link
            | Self::TextField
            | Self::CheckBox
            | Self::RadioButton
            | Self::ComboBox
            | Self::ListItem
            | Self::MenuItem
            | Self::Tab
            | Self::TreeItem
            | Self::Slider
            | Self::Text
            | Self::Image => false,
        }
    }

    /// The role `word` names.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.word() == word)
    }
}
