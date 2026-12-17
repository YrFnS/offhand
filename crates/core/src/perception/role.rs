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
