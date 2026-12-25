//! The windows a window owns, read into its snapshot: a menu it has open,
//! a dialog its app opened from it.
//!
//! A platform says which they are (`Platform::owned`), front first, and
//! each is read as a window is. Their elements come first in the snapshot
//! and are numbered in one sequence with the window's own, so the size cap
//! cuts the window's elements before theirs: what is in front of a window
//! is what a caller acts on next. Each part is printed under one line that
//! says what it is, by the role of its root: a menu, a dialog, or with any
//! other root a window. A window that owns none prints no such line: its
//! snapshot is what it was before a platform answered.
//!
//! A snapshot remembers which owned window holds each of those elements,
//! and the window that owned it. The session asks the platform again
//! before it acts on one (`session::fresh`), and posts for it to that
//! window and no other (`session::own_post`).

use serde_json::{Value, json};

use super::role::Role;
use super::snapshot::Snapshot;
use super::surfaces::Surface;
use super::view::View;
use crate::error::{Error, ErrorCode};
use crate::platform::{ElementHandle, Platform, RawElement, WindowHandle};

/// What is printed before the window's own elements, when something was
/// printed in front of them.
const WINDOW: &str = "the window behind it:";

/// What a window the snapshot's window owns is told as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Menu,
    Dialog,
    /// Its root is neither: a tooltip, a list a field dropped down.
    Other,
}

impl Kind {
    const fn of(root: Role) -> Self {
        match root {
            Role::Menu => Self::Menu,
            Role::Window | Role::Dialog => Self::Dialog,
            Role::Button
            | Role::Link
            | Role::TextField
            | Role::CheckBox
            | Role::RadioButton
            | Role::ComboBox
            | Role::List
            | Role::ListItem
            | Role::Table
            | Role::MenuItem
            | Role::Tab
            | Role::TreeItem
            | Role::Slider
            | Role::Group
            | Role::Heading
            | Role::Text
            | Role::Image
            | Role::Document
            | Role::Other => Self::Other,
        }
    }

    /// Its word in the JSON form.
    const fn word(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::Dialog => "dialog",
            Self::Other => "window",
        }
    }

    /// The line printed before its elements.
    const fn heading(self) -> &'static str {
        match self {
            Self::Menu => "menu in front of the window:",
            Self::Dialog => "dialog in front of the window:",
            Self::Other => "another window in front of the window:",
        }
    }
}

/// One window the snapshot's window owns, and where its elements are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Layer {
    window: WindowHandle,
    /// The window that owned it when it was read: the snapshot's own.
    owner: WindowHandle,
    kind: Kind,
    /// The ids of its first and of its last element.
    first: u32,
    last: u32,
}

impl Snapshot {
    /// The snapshot of `window` with the windows it owns right now: each
    /// one `Platform::owned` names is read, then `window` itself. One that
    /// is gone by the time it is read, as a menu can be, is left out. One
    /// the platform refuses to read is a dialog with nothing in it.
    pub fn read(platform: &mut dyn Platform, window: WindowHandle) -> Result<Self, Error> {
        let owned = platform.owned(window)?;
        let read = Self::whole(owned, window, &mut |at| platform.snapshot(at).map(Some))?;
        // A snapshot is never None.
        read.ok_or_else(|| Error::new(ErrorCode::Io, "the window was not read"))
    }

    /// `read` by `Platform::glance`: every handle the platform gave out lives
    /// on, and this names no element. None where the platform cannot.
    pub fn glance(
        platform: &mut dyn Platform,
        window: WindowHandle,
    ) -> Result<Option<Self>, Error> {
        let owned = platform.owned(window)?;
        Self::whole(owned, window, &mut |at| platform.glance(at))
    }

    /// `window` and the windows it `owns`, each as `read` reads it. None as
    /// soon as that answers so.
    fn whole(
        owns: Vec<WindowHandle>,
        window: WindowHandle,
        read: &mut dyn FnMut(WindowHandle) -> Result<Option<RawElement>, Error>,
    ) -> Result<Option<Self>, Error> {
        let mut owned = Vec::new();
        for handle in owns {
            match read(handle) {
                Ok(Some(tree)) => owned.push((handle, tree)),
                Ok(None) => return Ok(None),
                Err(gone) if gone.code == ErrorCode::StaleRef => {}
                Err(refused) if refused.code == ErrorCode::Refused => {
                    let mut unread = RawElement::new(ElementHandle(0), Role::Dialog, "");
                    unread.state.enabled = false;
                    owned.push((handle, unread));
                }
                Err(error) => return Err(error),
            }
        }
        let root = read(window)?;
        Ok(root.map(|root| Self::with_owned(window, owned, root)))
    }

    /// Whether what this snapshot of `window` shows on screen reads
    /// otherwise than when it was last read or asked about. None when the
    /// platform cannot tell quickly, or the windows `window` owns are not
    /// the ones the snapshot was read with: only a new read says then.
    pub fn moved(
        &self,
        platform: &mut dyn Platform,
        window: WindowHandle,
    ) -> Result<Option<bool>, Error> {
        let owned = platform.owned(window)?;
        if !owned
            .iter()
            .eq(self.layers.iter().map(|layer| &layer.window))
        {
            return Ok(None);
        }
        for shown in owned.into_iter().chain([window]) {
            match platform.moved(shown)? {
                Some(false) => {}
                moved => return Ok(moved),
            }
        }
        Ok(Some(false))
    }

    /// Numbers the tree of each of `owned`, the windows `window` owns, in
    /// their order, and then `root`, the tree of `window` itself, on from
    /// there. With none owned it is `from_tree(root)`.
    pub fn with_owned(
        window: WindowHandle,
        owned: Vec<(WindowHandle, RawElement)>,
        root: RawElement,
    ) -> Self {
        let mut snapshot = Self {
            elements: Vec::new(),
            handles: Vec::new(),
            identities: Vec::new(),
            layers: Vec::new(),
        };
        for (handle, tree) in owned {
            let kind = Kind::of(tree.role);
            let before = snapshot.elements.len();
            snapshot.number(tree);
            let id = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
            snapshot.layers.push(Layer {
                window: handle,
                owner: window,
                kind,
                first: id(before + 1),
                last: id(snapshot.elements.len()),
            });
        }
        snapshot.number(root);
        snapshot
    }

    /// The windows it owned, as what is open in front of the window.
    pub(super) fn owned_surfaces(&self) -> Vec<Surface<'_>> {
        let surface = |layer: &Layer| {
            let root = self.element(layer.first);
            Surface {
                kind: match layer.kind {
                    Kind::Menu | Kind::Dialog => layer.kind.word(),
                    Kind::Other => root.map_or(layer.kind.word(), |root| root.role.word()),
                },
                name: root.map_or("", |root| &root.name),
                first: layer.first,
                last: layer.last,
            }
        };
        self.layers.iter().map(surface).collect()
    }

    fn layer(&self, id: u32) -> Option<&Layer> {
        let holds = |layer: &&Layer| (layer.first..=layer.last).contains(&id);
        self.layers.iter().find(holds)
    }

    /// The window that holds `#id` when it is one the snapshot's window
    /// owned, with that owner. None for an element of the window itself.
    pub fn owned(&self, id: u32) -> Option<(WindowHandle, WindowHandle)> {
        self.layer(id).map(|layer| (layer.window, layer.owner))
    }

    /// As `owned`, for the element behind `handle`.
    pub fn owned_of(&self, handle: ElementHandle) -> Option<WindowHandle> {
        let place = self.handles.iter().position(|held| *held == handle)?;
        let id = u32::try_from(place + 1).ok()?;
        self.owned(id).map(|(window, _)| window)
    }
}

impl View<'_> {
    /// The line that goes before `#id`, when the element printed before it
    /// was of another part of the snapshot, which `part` keeps: a window
    /// the snapshot's window owns, or that window itself. None in a
    /// snapshot of a window that owned nothing.
    pub(super) fn heading(&self, id: u32, part: &mut Option<usize>) -> Option<&'static str> {
        let layers = self.layers;
        let holds = |layer: &Layer| (layer.first..=layer.last).contains(&id);
        let now = layers.iter().position(holds).unwrap_or(layers.len());
        if layers.is_empty() || *part == Some(now) {
            return None;
        }
        *part = Some(now);
        Some(layers.get(now).map_or(WINDOW, |layer| layer.kind.heading()))
    }

    /// The owned windows of the snapshot for its JSON form: for each, what
    /// it is told as and the ids of its first and last element. None for a
    /// window that owned nothing, whose JSON form has no such key.
    pub(super) fn owned_json(&self) -> Option<Value> {
        let one = |layer: &Layer| json!({ "kind": layer.kind.word(), "first": layer.first, "last": layer.last });
        let all: Vec<Value> = self.layers.iter().map(one).collect();
        (!all.is_empty()).then_some(Value::Array(all))
    }
}
