//! The rows of a tree and of a report list, on a desktop of offhand's own:
//! a closed branch reads as collapsed and what is in it is not listed,
//! `expand` lists it and `collapse` takes it away again, and a row of the
//! list is one line with its columns. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_tree -- --ignored --nocapture
//! --test-threads 1`.
//!
//! The apps are System Information, by its English names, and a stand-in:
//! a copy of this test program under another file name (offhand reads no
//! window of its own program), started on the desktop the test made, in a
//! job that ends with the test. Nothing of either comes to the person's
//! desktop, and nothing posts input: every action goes through
//! accessibility.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use offhand_core::config::Limits;
use offhand_core::perception::{Filter, Role, Snapshot};
use offhand_core::platform::{ElementAction, OpenTarget, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, find, in_front, same_front, wait_for};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    HTREEITEM, ICC_LISTVIEW_CLASSES, ICC_TREEVIEW_CLASSES, INITCOMMONCONTROLSEX,
    InitCommonControlsEx, LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVIF_TEXT, LVITEMW, LVM_INSERTCOLUMNW,
    LVM_INSERTITEMW, LVM_SETCOLUMNORDERARRAY, LVM_SETITEMTEXTW, LVS_REPORT, TVE_EXPAND, TVI_LAST,
    TVI_ROOT, TVIF_TEXT, TVINSERTSTRUCTW, TVINSERTSTRUCTW_0, TVITEMW, TVM_EXPAND, TVM_INSERTITEMW,
    TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT, WC_LISTVIEWW, WC_TREEVIEWW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, ES_PASSWORD, GetMessageW, MSG, SendMessageW,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{PCWSTR, PWSTR, w};

/// How the file name of the copy that is the stand-in begins. Only a test
/// here makes such a copy, and starts it on the desktop it made.
const COPY: &str = "offhand-tree-stand-in-";
/// The columns of the stand-in's list as its app counts them, each with its
/// width. The second is one that a person hid.
const COLUMNS: [(&str, i32); 4] = [("Name", 90), ("Note", 0), ("Size", 90), ("Kind", 90)];
/// Their places on screen, from left to right: a person dragged them.
const ORDER: [i32; 4] = [3, 2, 0, 1];
/// The rows of the stand-in's list.
const ROWS: [[&str; 4]; 3] = [
    ["one", "unseen", "4 KB", "Text"],
    ["two", "unseen", "", "Image"],
    ["three", "unseen", "8 KB", ""],
];

/// A string as Windows takes it, which it may write to but does not.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Puts a row called `name` in the tree, below `parent`.
fn branch(tree: HWND, parent: HTREEITEM, name: &str) -> HTREEITEM {
    let mut name = wide(name);
    let item = TVITEMW {
        mask: TVIF_TEXT,
        pszText: PWSTR(name.as_mut_ptr()),
        ..Default::default()
    };
    let row = TVINSERTSTRUCTW {
        hParent: parent,
        hInsertAfter: TVI_LAST,
        Anonymous: TVINSERTSTRUCTW_0 { item },
    };
    // SAFETY: the tree is this thread's own, and `row` and the name it
    // points to outlive the call.
    let made = unsafe {
        let row = LPARAM(&raw const row as isize);
        SendMessageW(tree, TVM_INSERTITEMW, None, Some(row))
    };
    assert_ne!(made.0, 0, "the tree takes the row");
    HTREEITEM(made.0)
}

/// Fills the list with `COLUMNS`, in their `ORDER`, and `ROWS`.
fn fill(list: HWND) {
    let send = |message, w: usize, l: isize| {
        // SAFETY: the list is this thread's own, and every `l` below is a
        // pointer to a value that outlives this call.
        unsafe { SendMessageW(list, message, Some(WPARAM(w)), Some(LPARAM(l))) }
    };
    for (at, (head, wide_by)) in COLUMNS.into_iter().enumerate() {
        let mut head = wide(head);
        let column = LVCOLUMNW {
            mask: LVCF_TEXT | LVCF_WIDTH,
            cx: wide_by,
            pszText: PWSTR(head.as_mut_ptr()),
            ..Default::default()
        };
        send(LVM_INSERTCOLUMNW, at, &raw const column as isize);
    }
    let order = ORDER.as_ptr() as isize;
    let ordered = send(LVM_SETCOLUMNORDERARRAY, ORDER.len(), order);
    assert_ne!(ordered.0, 0, "the list takes the order");
    for (row, texts) in ROWS.iter().enumerate() {
        for (column, text) in texts.iter().enumerate() {
            let mut text = wide(text);
            let item = LVITEMW {
                mask: LVIF_TEXT,
                iItem: row as i32,
                iSubItem: column as i32,
                pszText: PWSTR(text.as_mut_ptr()),
                ..Default::default()
            };
            let message = [LVM_INSERTITEMW, LVM_SETITEMTEXTW][column.min(1)];
            // The first message takes no row in `w`, the second does.
            let w = if column == 0 { 0 } else { row };
            send(message, w, &raw const item as isize);
        }
    }
}

/// Not a test: what the copy of this program runs. Alone it does nothing.
#[test]
#[ignore = "the stand-in the other tests start"]
fn stand_in_window() {
    let program = std::env::current_exe().expect("a program has a path");
    let copy = program.file_stem().and_then(|name| name.to_str());
    if !copy.is_some_and(|name| name.starts_with(COPY)) {
        return;
    }
    let classes = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_TREEVIEW_CLASSES | ICC_LISTVIEW_CLASSES,
    };
    // SAFETY: `classes` says its own size and outlives the call.
    let ready = unsafe { InitCommonControlsEx(&raw const classes) };
    assert!(ready.as_bool(), "the system's controls are there");
    let make = |class: PCWSTR, name: PCWSTR, style: WINDOW_STYLE, at: [i32; 4], parent| {
        let [x, y, wide, high] = at;
        // SAFETY: the class names and the names are literals that end in a
        // zero, and every other argument is a value or none.
        let made = unsafe {
            let instance = GetModuleHandleW(None).expect("this program's module");
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                name,
                style | WS_VISIBLE,
                x,
                y,
                wide,
                high,
                parent,
                None,
                Some(instance.into()),
                None,
            )
        };
        made.expect("the window is made")
    };
    // A plain window of the system's: it needs no procedure of its own.
    let frame = WS_OVERLAPPEDWINDOW;
    let main = make(
        w!("STATIC"),
        w!("stand-in"),
        frame,
        [40, 40, 460, 460],
        None,
    );
    let child = |class, name, style: u32, at| {
        make(class, name, WS_CHILD | WINDOW_STYLE(style), at, Some(main))
    };
    let style = TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT;
    let tree = child(WC_TREEVIEWW, w!(""), style, [10, 10, 200, 150]);
    let list = child(WC_LISTVIEWW, w!(""), LVS_REPORT, [10, 170, 400, 120]);
    let secret = [10, 300, 200, 30];
    child(w!("EDIT"), w!("dummy-string"), ES_PASSWORD as u32, secret);
    let fruit = branch(tree, TVI_ROOT, "Fruit");
    branch(tree, fruit, "Apple");
    let metal = branch(tree, TVI_ROOT, "Metal");
    branch(tree, metal, "Iron");
    let open = (WPARAM(TVE_EXPAND.0 as usize), LPARAM(fruit.0));
    // SAFETY: the tree is this thread's own and `fruit` is a row of it.
    unsafe { SendMessageW(tree, TVM_EXPAND, Some(open.0), Some(open.1)) };
    fill(list);
    let mut message = MSG::default();
    // SAFETY: the pointers are to `message`, which outlives the calls.
    unsafe {
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

/// The stand-in process, ended and its program file removed when dropped.
struct StandIn {
    job: Job,
    program: PathBuf,
}

impl StandIn {
    fn start(desktop: &str) -> Self {
        let this = std::env::current_exe().expect("this program has a path");
        let program = std::env::temp_dir().join(format!("{COPY}{}.exe", std::process::id()));
        std::fs::copy(this, &program).expect("the program is copied");
        let stand_in = Self {
            job: Job::new(),
            program,
        };
        // On that desktop from its first moment, as an app `open` starts is.
        let arguments = "--ignored --exact stand_in_window --nocapture";
        let started = start(&stand_in.job, desktop, &stand_in.program, arguments);
        started.expect("the copy starts");
        stand_in
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.job.end();
        // Windows lets the file go a moment after its process ended.
        _ = wait_for(|| std::fs::remove_file(&self.program).ok());
    }
}

/// Reads `window` until `is` holds of its text, and prints that.
fn read(
    platform: &mut WindowsPlatform,
    window: WindowHandle,
    what: &str,
    is: impl Fn(&str) -> bool,
) -> (RawElement, String) {
    let mut last = String::new();
    let read = wait_for(|| {
        let started = Instant::now();
        let root = platform.snapshot(window).ok()?;
        let took = started.elapsed();
        let snapshot = Snapshot::from_tree(root.clone());
        let view = snapshot.view(&Filter::default(), &Limits::default());
        last = view.expect("no subtree is named").to_text();
        is(&last).then(|| {
            let chars = last.chars().count();
            println!("READ {what}: {chars} characters in {took:?}\n{last}");
            root
        })
    });
    (read.unwrap_or_else(|| panic!("{what}:\n{last}")), last)
}

/// Acts on the row of the tree called `name`, which must work.
fn act(platform: &mut WindowsPlatform, root: &RawElement, name: &str, action: &ElementAction) {
    let row = find(root, Role::TreeItem, name);
    let said = platform.act(row.handle, action);
    assert_eq!(said, Ok(()), "{action:?} on {name:?}");
}

/// Whether the branch called `name` is open, as the snapshot has it.
fn open(root: &RawElement, name: &str) -> Option<bool> {
    find(root, Role::TreeItem, name).state.expanded
}

/// Every row reads the same alone as in the snapshot: a look for a change
/// compares the two, and would else see one each time.
fn rows_read_alone(platform: &mut WindowsPlatform, root: &RawElement) {
    let rows = || all(root).into_iter().filter(|e| e.role == Role::ListItem);
    assert!(rows().count() > 1);
    for row in rows() {
        assert!(
            row.children.is_empty(),
            "its columns are its value: {row:?}"
        );
        let alone = platform.element(row.handle).expect("the row reads alone");
        assert_eq!((&alone.name, &alone.value), (&row.name, &row.value));
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts System Information on it"]
fn a_closed_branch_of_system_information_is_expanded_and_collapsed() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let app = OpenTarget::App("System Information".to_owned());
    platform.open(&app, 0).expect("the app starts");
    let window = wait_for(|| platform.windows().ok()?.first().map(|window| window.handle));
    let window = window.expect("the app has a window");
    let filled = |text: &str| text.contains("\"OS Name\"=");
    let (root, text) = read(&mut platform, window, "filled", filled);
    assert_eq!(open(&root, "System Summary"), Some(true));
    assert_eq!(open(&root, "Components"), Some(false));
    assert!(!text.contains("\"Multimedia\""), "Components is closed");
    rows_read_alone(&mut platform, &root);

    act(&mut platform, &root, "Components", &ElementAction::Expand);
    let is_open = |text: &str| text.contains("\"Multimedia\"");
    let (root, text) = read(&mut platform, window, "Components open", is_open);
    assert_eq!(open(&root, "Components"), Some(true));
    assert!(!text.contains("\"Audio Codecs\""), "Multimedia is closed");
    // A row with nothing in it offers no expand.
    assert!(!find(&root, Role::TreeItem, "Display").capabilities.expand);

    act(&mut platform, &root, "Components", &ElementAction::Collapse);
    let (root, _) = read(&mut platform, window, "closed again", |t| !is_open(t));
    assert_eq!(open(&root, "Components"), Some(false));
    drop(platform);
    same_front(front);
}

#[test]
#[ignore = "makes a desktop of its own and starts a copy of this program on it"]
fn a_tree_a_report_list_and_a_password_of_the_systems_controls_are_read() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let stand_in = StandIn::start(&desktop);
    let window = wait_for(|| {
        let windows = platform.windows().ok()?;
        let found = windows.into_iter().find(|w| w.title == "stand-in");
        found.map(|window| window.handle)
    });
    let window = window.expect("the stand-in shows its window");
    let filled = |text: &str| text.contains("listitem \"three\"=");
    let (root, text) = read(&mut platform, window, "filled", filled);
    assert_eq!(open(&root, "Fruit"), Some(true));
    assert_eq!(open(&root, "Metal"), Some(false));
    assert!(text.contains("\"Apple\"") && !text.contains("\"Iron\""));
    let value = |name| find(&root, Role::ListItem, name).value;
    // As a person sees them: in their order, without the hidden one.
    assert_eq!(value("one").as_deref(), Some("Text | 4 KB"));
    assert_eq!(value("two").as_deref(), Some("Image"));
    // The empty column keeps its place.
    assert_eq!(value("three").as_deref(), Some(" | 8 KB"));
    rows_read_alone(&mut platform, &root);
    assert!(text.contains(" password"), "{text}");
    assert!(!text.contains("dummy-string"), "a password was read");

    act(&mut platform, &root, "Metal", &ElementAction::Expand);
    let (root, _) = read(&mut platform, window, "Metal open", |text| {
        text.contains("\"Iron\"")
    });
    act(&mut platform, &root, "Fruit", &ElementAction::Collapse);
    let (root, _) = read(&mut platform, window, "Fruit closed", |text| {
        !text.contains("\"Apple\"")
    });
    assert_eq!(open(&root, "Fruit"), Some(false));
    drop(stand_in);
    drop(platform);
    same_front(front);
}
