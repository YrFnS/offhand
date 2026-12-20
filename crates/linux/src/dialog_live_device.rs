//! How the display tests of the question window act as the person, and as
//! the programs that must not pass for one.
//!
//! The person: on a virtual server no device but XTEST can post input, and
//! XTEST can name a device. An event of XInput 1 of the type "device button
//! press" that names the server's own stand-in mouse ("Xvfb mouse", a
//! slave pointer that is no XTEST device) is an event the server gives that
//! device's own, and X cannot tell it from the device's. That is the only
//! way a display test reaches the answers Yes and No, and it is the limit
//! `dialog` states.

use x11rb::connection::RequestConnection;
use x11rb::protocol::xinput::{
    self, ChangeMode, ConnectionExt as _, DeviceType, HierarchyChange, HierarchyChangeData,
    HierarchyChangeDataAddMaster, HierarchyChangeDataAttachSlave, HierarchyChangeDataRemoveMaster,
};
use x11rb::protocol::xproto::{
    BUTTON_RELEASE_EVENT, ConnectionExt as _, MOTION_NOTIFY_EVENT, Window as Id,
};
use x11rb::protocol::xtest::ConnectionExt as _;

use crate::capture_tests::done;
use crate::dialog_live_support::placed;
use crate::dialog_paint::{Rect, buttons};
use crate::input::fake;
use crate::x11::Desktop;
use crate::xinput::xtest_devices;

/// The id of the server's stand-in mouse: a slave pointer with no XTEST
/// property.
pub(crate) fn mouse(own: &Desktop) -> u8 {
    let infos = own.conn().xinput_xi_query_device(xinput::Device::ALL);
    let infos = infos.expect("a request").reply().expect("an answer").infos;
    let xtest = xtest_devices(own).expect("the devices");
    let mut slaves = infos
        .iter()
        .filter(|one| one.type_ == DeviceType::SLAVE_POINTER);
    let mouse = slaves.find(|one| !xtest.contains(&one.deviceid));
    u8::try_from(
        mouse
            .expect("a slave pointer that is no XTEST one")
            .deviceid,
    )
    .expect("id")
}

/// A press (or, with `press` false, a release) of `button` by the device
/// `device`, as XInput 1 names it, at the screen point (`x`, `y`).
pub(crate) fn device_button(
    own: &Desktop,
    device: u8,
    press: bool,
    button: u8,
    (x, y): (i16, i16),
) {
    let found = own.conn().extension_information("XInputExtension");
    let first = found.expect("a request").expect("XInput").first_event;
    // XInput 1: DeviceButtonPress is its fourth event, DeviceButtonRelease its fifth.
    let kind = first + if press { 3 } else { 4 };
    let sent = own
        .conn()
        .xtest_fake_input(kind, button, 0, own.root, x, y, device);
    done(sent);
}

/// A point of the screen.
pub(crate) type Point = (i32, i32);

/// A click through `device` that presses at `from` and releases at `to`,
/// both screen points. The pointer is moved by the XTEST pointer, as a
/// program that has no mouse would.
pub(crate) fn click(own: &Desktop, device: u8, button: u8, (from, to): (Point, Point)) {
    let at = |value: i32| i16::try_from(value).expect("on the screen");
    let go = |(x, y): Point| fake(own, MOTION_NOTIFY_EVENT, 0, at(x), at(y)).expect("a move");
    go(from);
    device_button(own, device, true, button, (at(from.0), at(from.1)));
    go(to);
    device_button(own, device, false, button, (at(to.0), at(to.1)));
    own.conn()
        .get_input_focus()
        .expect("a request")
        .reply()
        .expect("an answer");
}

/// A press of button `down` and a release of button `up` through `device`
/// at one screen point.
pub(crate) fn mixed(own: &Desktop, device: u8, (down, up): (u8, u8), (x, y): Point) {
    let at = |value: i32| i16::try_from(value).expect("on the screen");
    fake(own, MOTION_NOTIFY_EVENT, 0, at(x), at(y)).expect("a move");
    device_button(own, device, true, down, (at(x), at(y)));
    device_button(own, device, false, up, (at(x), at(y)));
    own.conn()
        .get_input_focus()
        .expect("a request")
        .reply()
        .expect("an answer");
}

/// The buttons of `window` as screen rectangles, No then Yes.
pub(crate) fn on_screen(own: &Desktop, window: Id) -> [Rect; 2] {
    let (x, y, width, height) = placed(own, window);
    buttons(width, height).map(|rect| Rect {
        x: rect.x + x,
        y: rect.y + y,
        ..rect
    })
}

pub(crate) fn middle(rect: Rect) -> Point {
    (rect.x + rect.width / 2, rect.y + rect.height / 2)
}

/// A master pointer and keyboard made while a question is up, taken away
/// again when this is dropped.
pub(crate) struct Master<'a> {
    own: &'a Desktop,
    /// The master pointer's id.
    pub(crate) pointer: u16,
}

impl<'a> Master<'a> {
    pub(crate) fn add(own: &'a Desktop) -> Self {
        let name = b"evil".to_vec();
        let data = HierarchyChangeDataAddMaster {
            send_core: true,
            enable: true,
            name,
        };
        // 4 bytes of header, 4 of fixed fields and the name, in units of 4.
        let add = HierarchyChange {
            len: 3,
            data: HierarchyChangeData::AddMaster(data),
        };
        done(own.conn().xinput_xi_change_hierarchy(&[add]));
        let before = Self::masters(own);
        let pointer = *before
            .iter()
            .find(|(_, kind)| *kind == DeviceType::MASTER_POINTER)
            .map(|(id, _)| id)
            .expect("a new pointer");
        Self { own, pointer }
    }

    /// The masters named "evil", with their kinds.
    fn masters(own: &Desktop) -> Vec<(u16, DeviceType)> {
        let infos = own.conn().xinput_xi_query_device(xinput::Device::ALL);
        let infos = infos.expect("a request").reply().expect("an answer").infos;
        let named = |name: &[u8]| name.starts_with(b"evil");
        let evil = infos.iter().filter(|one| named(&one.name));
        evil.map(|one| (one.deviceid, one.type_)).collect()
    }

    /// Attaches the slave `device` to this master.
    pub(crate) fn attach(&self, device: u8) {
        let data = HierarchyChangeDataAttachSlave {
            deviceid: device.into(),
            master: self.pointer,
        };
        let attach = HierarchyChange {
            len: 2,
            data: HierarchyChangeData::AttachSlave(data),
        };
        done(self.own.conn().xinput_xi_change_hierarchy(&[attach]));
    }

    /// Makes this master's pointer the one this client's XTEST goes to,
    /// and puts it at the screen point.
    pub(crate) fn take_over(&self, (x, y): Point) {
        let conn = self.own.conn();
        done(conn.xinput_xi_set_client_pointer(0, self.pointer));
        let fixed = |value: i32| value << 16;
        done(conn.xinput_xi_warp_pointer(
            0,
            self.own.root,
            0,
            0,
            0,
            0,
            fixed(x),
            fixed(y),
            self.pointer,
        ));
    }
}

impl Drop for Master<'_> {
    fn drop(&mut self) {
        // Back to the first master pointer and keyboard.
        let data = HierarchyChangeDataRemoveMaster {
            deviceid: self.pointer,
            return_mode: ChangeMode::ATTACH,
            return_pointer: 2,
            return_keyboard: 3,
        };
        let remove = HierarchyChange {
            len: 3,
            data: HierarchyChangeData::RemoveMaster(data),
        };
        _ = self.own.conn().xinput_xi_set_client_pointer(0, 2u16);
        _ = self.own.conn().xinput_xi_change_hierarchy(&[remove]);
        _ = self
            .own
            .conn()
            .get_input_focus()
            .map(|cookie| cookie.reply());
    }
}

/// Lets go of every button of the mouse and of the XTEST pointer when it is
/// dropped, however the test ends. A test that sends a press with no
/// release of its own (a chord, a release of another button) leaves a
/// button down on the server's master pointer, and the tests after it
/// would find the pointer held.
pub(crate) struct Released<'a> {
    own: &'a Desktop,
    device: u8,
}

impl<'a> Released<'a> {
    pub(crate) fn new(own: &'a Desktop, device: u8) -> Self {
        Self { own, device }
    }
}

impl Drop for Released<'_> {
    fn drop(&mut self) {
        let conn = self.own.conn();
        let asked = conn
            .query_pointer(self.own.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok());
        if let Some(held) = asked.filter(|reply| u16::from(reply.mask) & 0x1f00 != 0) {
            println!("A BUTTON WAS LEFT DOWN: mask {:#x}", u16::from(held.mask));
        }
        let at = asked.map_or((0, 0), |reply| (reply.root_x, reply.root_y));
        let found = conn.extension_information("XInputExtension");
        let first = found.ok().flatten().map_or(0, |found| found.first_event);
        for button in 1..=3 {
            // Errors are ignored: a release of a button that is not down
            // is dropped, and one the device has not is refused.
            _ = conn.xtest_fake_input(first + 4, button, 0, self.own.root, at.0, at.1, self.device);
            _ = conn.xtest_fake_input(
                BUTTON_RELEASE_EVENT,
                button,
                0,
                self.own.root,
                at.0,
                at.1,
                0,
            );
        }
        _ = conn.get_input_focus().map(|cookie| cookie.reply());
    }
}
