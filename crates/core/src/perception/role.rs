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
    /// A table, with its rows or its cells in it.
    Table,
    Menu,
    MenuItem,
    Tab,
    TreeItem,
    Slider,
    Window,
    Dialog,
    Group,
    /// What a part of a page or a document is called. A platform leaves one
    /// with no letter in it a `Text`: a number that a point lands on may be
    /// that of a card, and is hidden where a text says it (`session::point`).
    Heading,
    Text,
    Image,
    Document,
    /// Any role the list above does not name.
    Other,
}

impl Role {
    /// Every role. `parse` reads this list, so a new role is added here as
    /// well as to `word`.
    pub const ALL: [Self; 22] = [
        Self::Button,
        Self::Link,
        Self::TextField,
        Self::CheckBox,
        Self::RadioButton,
        Self::ComboBox,
        Self::List,
        Self::ListItem,
        Self::Table,
        Self::Menu,
        Self::MenuItem,
        Self::Tab,
        Self::TreeItem,
        Self::Slider,
        Self::Window,
        Self::Dialog,
        Self::Group,
        Self::Heading,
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
            Self::Table => "table",
            Self::Menu => "menu",
            Self::MenuItem => "menuitem",
            Self::Tab => "tab",
            Self::TreeItem => "treeitem",
            Self::Slider => "slider",
            Self::Window => "window",
            Self::Dialog => "dialog",
            Self::Group => "group",
            Self::Heading => "heading",
            Self::Text => "text",
            Self::Image => "image",
            Self::Document => "document",
            Self::Other => "other",
        }
    }

    /// Whether an element of this role is there for the ones inside it, so
    /// that the pointer in its middle is on one of those and not on what its
    /// name says. A heading is one, as many hold a link. `Other` is one: a
    /// toolbar and a tree have no role of their own here.
    pub const fn holds_others(self) -> bool {
        match self {
            Self::Window
            | Self::Dialog
            | Self::Document
            | Self::Group
            | Self::List
            | Self::Table
            | Self::Menu
            | Self::Heading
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

    /// Whether an element of this role is its name and nothing more: words
    /// that are there to be read.
    pub const fn is_read(self) -> bool {
        matches!(self, Self::Heading | Self::Text)
    }

    /// The role `word` names.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.word() == word)
    }
}
