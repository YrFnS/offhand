//! What a read of a window of about 500 elements costs, request by request,
//! and what one step costs: a line that changes the window, and the reads
//! until it is at rest. Ignored by default; run by hand with
//! `cargo test --release -p offhand-windows --test read_cost -- --ignored --nocapture`.
//!
//! The window is one of Windows Forms that Windows PowerShell makes on a
//! desktop of offhand's own: labels, text fields, check boxes and a list.
//! Nothing of it comes to the person's desktop, and nothing posts input.
//!
//! A read asks the app three times (`tree.rs`): for the window's element, for
//! its tree, and for what its elements hold, which is a request of its own so
//! that a password's value is never asked for. Nothing a test may call makes
//! one of them alone, so `Requests` makes them again, with the properties and
//! the filters of `tree/asked.rs`, `tree/held.rs` and `tree/columns.rs`: it
//! has to follow those. The whole read and the look are the platform's own.
//!
//! Every time is printed and none is held to anything: a busy machine is slow.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;

use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role};
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, in_front, same_front, wait_for};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode, AutomationElementMode_Full, AutomationElementMode_None, CUIAutomation8,
    IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition, TreeScope_Subtree,
    UIA_AriaRolePropertyId, UIA_BoundingRectanglePropertyId, UIA_CONTROLTYPE_ID,
    UIA_ControlTypePropertyId, UIA_DataItemControlTypeId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId, UIA_FrameworkIdPropertyId,
    UIA_GridColumnCountPropertyId, UIA_GridRowCountPropertyId, UIA_HasKeyboardFocusPropertyId,
    UIA_IsEnabledPropertyId, UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_IsGridItemPatternAvailablePropertyId, UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsItemContainerPatternAvailablePropertyId, UIA_IsKeyboardFocusablePropertyId,
    UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId, UIA_IsScrollPatternAvailablePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId, UIA_IsTextPatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
    UIA_LegacyIAccessibleDescriptionPropertyId, UIA_LegacyIAccessibleValuePropertyId,
    UIA_ListItemControlTypeId, UIA_NamePropertyId, UIA_NativeWindowHandlePropertyId,
    UIA_PROPERTY_ID, UIA_RangeValueIsReadOnlyPropertyId, UIA_RangeValueValuePropertyId,
    UIA_RuntimeIdPropertyId, UIA_ScrollHorizontallyScrollablePropertyId,
    UIA_ScrollVerticalScrollPercentPropertyId, UIA_ScrollVerticalViewSizePropertyId,
    UIA_ScrollVerticallyScrollablePropertyId, UIA_SelectionItemIsSelectedPropertyId,
    UIA_SliderControlTypeId, UIA_SpinnerControlTypeId, UIA_TextControlTypeId,
    UIA_ToggleToggleStatePropertyId, UIA_ValueIsReadOnlyPropertyId, UIA_ValueValuePropertyId,
};
use windows::core::Result;

/// How often the window is read, and how many steps are taken.
const TIMES: usize = 10;

/// A window with five labels, five text fields and five check boxes in each
/// of `ROWS` rows, and a list of as many rows as there are of each. It has no
/// buttons of its own, and no name in it may match a risk rule.
const WINDOW: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in'; Width=1500; Height=720; \
        StartPosition='Manual'; Left=0; Top=0; ControlBox=$false }; \
    $list = New-Object Windows.Forms.ListBox -Property @{ \
        Left=1260; Top=8; Width=200; Height=640 }; \
    foreach ($row in 0..(ROWS - 1)) { foreach ($column in 0..4) { \
        $n = 5 * $row + $column + 1; $x = 250 * $column; $y = 26 * $row + 8; \
        $form.Controls.Add((New-Object Windows.Forms.Label -Property @{ \
            Text=('Label ' + $n); Left=($x + 4); Top=$y; Width=60 })); \
        $form.Controls.Add((New-Object Windows.Forms.TextBox -Property @{ \
            AccessibleName=('Field ' + $n); Text=('text ' + $n); \
            Left=($x + 66); Top=$y; Width=80 })); \
        $form.Controls.Add((New-Object Windows.Forms.CheckBox -Property @{ \
            Text=('Option ' + $n); Left=($x + 150); Top=$y; Width=90 })); \
        [void]$list.Items.Add('Row ' + $n) } }; \
    $form.Controls.Add($list); [Windows.Forms.Application]::Run($form)";

/// Shows the window with `rows` rows of controls, and gives its handle.
fn show(platform: &mut WindowsPlatform, job: &Job, rows: u32) -> WindowHandle {
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let script = WINDOW.replace("ROWS", &rows.to_string());
    let arguments = format!("-NoProfile -Sta -Command \"{script}\"");
    start(job, &desktop, &own_forms::shell(), &arguments).expect("the stand-in starts");
    own_forms::listed(platform, "stand-in")
}

/// What `tree/asked.rs` asks of every element of the tree.
const TREE_PROPERTIES: [UIA_PROPERTY_ID; 32] = [
    UIA_RuntimeIdPropertyId,
    UIA_NativeWindowHandlePropertyId,
    UIA_ControlTypePropertyId,
    UIA_FrameworkIdPropertyId,
    UIA_AriaRolePropertyId,
    UIA_NamePropertyId,
    UIA_BoundingRectanglePropertyId,
    UIA_IsOffscreenPropertyId,
    UIA_IsEnabledPropertyId,
    UIA_HasKeyboardFocusPropertyId,
    UIA_IsKeyboardFocusablePropertyId,
    UIA_IsPasswordPropertyId,
    UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId,
    UIA_ToggleToggleStatePropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_SelectionItemIsSelectedPropertyId,
    UIA_IsValuePatternAvailablePropertyId,
    UIA_ValueIsReadOnlyPropertyId,
    UIA_IsTextPatternAvailablePropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId,
    UIA_RangeValueIsReadOnlyPropertyId,
    UIA_IsScrollPatternAvailablePropertyId,
    UIA_ScrollHorizontallyScrollablePropertyId,
    UIA_ScrollVerticallyScrollablePropertyId,
    UIA_ScrollVerticalScrollPercentPropertyId,
    UIA_ScrollVerticalViewSizePropertyId,
    UIA_IsItemContainerPatternAvailablePropertyId,
    UIA_GridColumnCountPropertyId,
    UIA_GridRowCountPropertyId,
];

/// What `tree/held.rs` asks of each element that may hold something, and
/// the two last that `tree/joined.rs` tells one without a runtime id by.
const HELD_PROPERTIES: [UIA_PROPERTY_ID; 9] = [
    UIA_RuntimeIdPropertyId,
    UIA_ValueValuePropertyId,
    UIA_LegacyIAccessibleDescriptionPropertyId,
    UIA_LegacyIAccessibleValuePropertyId,
    UIA_IsValuePatternAvailablePropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId,
    UIA_RangeValueValuePropertyId,
    UIA_ControlTypePropertyId,
    UIA_NamePropertyId,
];

/// What is timed of one read, in the order `Requests::apart` gives it.
const APART: [&str; 4] = [
    "1 the window's element",
    "2 the tree",
    "3 what the elements hold",
    "2 and 3 in one, which no read asks",
];

/// The requests of a read, made again (the module's note), and one that asks
/// the whole tree for what it holds too. A read makes no such request: it
/// would ask a password field for its value. This window has none.
struct Requests {
    automation: IUIAutomation2,
    tree: IUIAutomationCacheRequest,
    held: IUIAutomationCacheRequest,
    both: IUIAutomationCacheRequest,
}

impl Requests {
    /// `wait` is how long the app has for one request, as on a desktop of
    /// offhand's own (`tree/long.rs`).
    fn new(wait: Duration) -> Result<Self> {
        let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: COM runs on this thread, which made the platform. Every call
        // is on a live COM object, and each variant outlives its call.
        unsafe {
            let automation: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            automation.SetConnectionTimeout(millis)?;
            automation.SetTransactionTimeout(millis)?;
            let is =
                |property, wanted: VARIANT| automation.CreatePropertyCondition(property, &wanted);
            let kind = |kind: UIA_CONTROLTYPE_ID| is(UIA_ControlTypePropertyId, kind.0.into());
            let control_view = automation.ControlViewCondition()?;
            // A column of a row that is off screen (`columns::off_screen`).
            let mut column = kind(UIA_TextControlTypeId)?;
            for also in [
                is(UIA_IsGridItemPatternAvailablePropertyId, true.into())?,
                automation.CreateOrCondition(
                    &is(UIA_FrameworkIdPropertyId, "Win32".into())?,
                    &is(UIA_FrameworkIdPropertyId, "WinForm".into())?,
                )?,
                is(UIA_IsOffscreenPropertyId, true.into())?,
                is(UIA_IsPasswordPropertyId, false.into())?,
            ] {
                column = automation.CreateAndCondition(&column, &also)?;
            }
            let listed = automation
                .CreateAndCondition(&control_view, &automation.CreateNotCondition(&column)?)?;
            // What may hold something and is no password (`held::condition`).
            let mut holds = is(UIA_IsValuePatternAvailablePropertyId, true.into())?;
            for row_or_slider in [
                UIA_ListItemControlTypeId,
                UIA_DataItemControlTypeId,
                UIA_SliderControlTypeId,
                UIA_SpinnerControlTypeId,
            ] {
                holds = automation.CreateOrCondition(&holds, &kind(row_or_slider)?)?;
            }
            let no_password = is(UIA_IsPasswordPropertyId, false.into())?;
            let may_hold = automation.CreateAndCondition(&no_password, &holds)?;
            let may_hold = automation.CreateAndCondition(&control_view, &may_hold)?;
            let request = |properties: &[UIA_PROPERTY_ID],
                           mode: AutomationElementMode,
                           filter: &IUIAutomationCondition|
             -> Result<IUIAutomationCacheRequest> {
                let request = automation.CreateCacheRequest()?;
                request.SetAutomationElementMode(mode)?;
                for &property in properties {
                    request.AddProperty(property)?;
                }
                request.SetTreeFilter(filter)?;
                request.SetTreeScope(TreeScope_Subtree)?;
                Ok(request)
            };
            let both = [&TREE_PROPERTIES[..], &HELD_PROPERTIES[..]].concat();
            let (full, none) = (AutomationElementMode_Full, AutomationElementMode_None);
            Ok(Self {
                tree: request(&TREE_PROPERTIES, full, &listed)?,
                held: request(&HELD_PROPERTIES, none, &may_hold)?,
                both: request(&both, full, &listed)?,
                automation,
            })
        }
    }

    /// What each of `APART` took for `window`.
    fn apart(&self, window: HWND) -> Result<[Duration; 4]> {
        let began = Instant::now();
        // SAFETY: `automation` is a live COM object; a handle that names no
        // window makes the call fail, not misbehave.
        let element = unsafe { self.automation.ElementFromHandle(window) }?;
        let mut took = [began.elapsed(); 4];
        let requests = [&self.tree, &self.held, &self.both];
        for (took, request) in took[1..].iter_mut().zip(requests) {
            let began = Instant::now();
            // SAFETY: both are live COM objects, which is all the call needs.
            let answer = unsafe { element.BuildUpdatedCache(request) };
            *took = began.elapsed();
            answer?;
        }
        Ok(took)
    }
}

/// Prints the least, the median and the most of `took`.
fn print(what: &str, took: &mut [Duration]) {
    took.sort();
    let median = (took[(took.len() - 1) / 2] + took[took.len() / 2]) / 2;
    let (least, most) = (took[0], took[took.len() - 1]);
    println!("RAN: {what:36} least {least:9.2?}, median {median:9.2?}, most {most:9.2?}");
}

/// The platform on a desktop of its own, with the default time for a request.
fn on_own_desktop() -> (WindowsPlatform, Duration) {
    let wait = Duration::from_millis(Limits::default().request_millis.into());
    let platform = WindowsPlatform::on_own_desktop(wait);
    let platform = platform.expect("Windows makes a desktop and UI Automation starts");
    (platform, wait)
}

const BUILD: &str = if cfg!(debug_assertions) {
    "a debug build"
} else {
    "a release build"
};

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn what_a_read_of_five_hundred_elements_costs() {
    let front = in_front();
    let (mut platform, wait) = on_own_desktop();
    let job = Job::new();
    let window = show(&mut platform, &job, 25);
    let elements = wait_for(|| {
        let read = platform.snapshot(window).expect("the window is read");
        Some(all(&read).len()).filter(|elements| *elements >= 500)
    })
    .expect("the window has its 500 elements");
    // The app has as long for a request about all of a window as a read gives it.
    let requests = Requests::new(wait * 15).expect("UI Automation starts");
    let (mut reads, mut looks) = (Vec::new(), Vec::new());
    let mut apart: [Vec<Duration>; 4] = Default::default();
    for _ in 0..TIMES {
        let began = Instant::now();
        let read = platform.snapshot(window).expect("the window is read");
        reads.push(began.elapsed());
        assert_eq!(all(&read).len(), elements);
        let began = Instant::now();
        let seen = platform.glance(window).expect("the window is looked at");
        looks.push(began.elapsed());
        assert_eq!(seen.map(|seen| all(&seen).len()), Some(elements));
        let took = requests.apart(HWND(window.0 as usize as *mut _));
        for (times, one) in apart.iter_mut().zip(took.expect("the app answers")) {
            times.push(one);
        }
    }
    println!("RAN: {elements} elements, read {TIMES} times by {BUILD}");
    print("a read, all of it", &mut reads);
    print("a look after a line, all of it", &mut looks);
    for (what, took) in APART.iter().zip(&mut apart) {
        print(what, took);
    }
    drop(job);
    same_front(front);
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn what_one_step_costs() {
    let front = in_front();
    let (mut platform, _) = on_own_desktop();
    let job = Job::new();
    let window = show(&mut platform, &job, 2);
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let (limits, actions) = (Limits::default(), Actions::default());
    let session = Session::unbound(Mode::Background, rules, limits, actions);
    let mut session = session.on_desktop(Desktop::Own).expect("background mode");
    session.bind(window).expect("the session had none");
    let is_box = |e: &&Element| e.role == Role::CheckBox && e.name == "Option 1";
    let (mut number, read) = session.observe(&mut platform).expect("the window is read");
    let elements = read.elements().len();
    let mut id = read.elements().iter().find(is_box).expect("it has it").id;
    let (mut lines, mut rests, mut steps) = (Vec::new(), Vec::new(), Vec::new());
    for step in 0..TIMES {
        let batch = parse_batch(&format!("click #{id}"), 1).expect("the line parses");
        let began = Instant::now();
        let ran = session.run(&mut platform, number, &batch);
        let line = began.elapsed();
        let stopped = ran.expect("the batch is taken").stopped;
        assert!(stopped.is_none(), "{stopped:?}");
        // What follows a batch before its caller is answered (`settle`).
        let settled = session.settle(&mut platform).expect("the window is read");
        let whole = began.elapsed();
        let now = settled.snapshot.elements().iter().find(is_box);
        let now = now.expect("the window still has it");
        assert_eq!(now.state.checked, Some(step % 2 == 0));
        (number, id) = (settled.number, now.id);
        println!("RAN: step {step}: the line {line:.2?}, at rest after {whole:.2?}");
        lines.push(line);
        rests.push(whole - line);
        steps.push(whole);
    }
    println!("RAN: {elements} elements, {TIMES} steps by {BUILD}");
    print("the line, with its looks", &mut lines);
    print("the reads until it is at rest", &mut rests);
    print("a step, all of it", &mut steps);
    drop(job);
    same_front(front);
}
