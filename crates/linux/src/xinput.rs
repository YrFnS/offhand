//! What the offhand's watch and its question window both ask of XInput 2:
//! whether the server can name the device behind an input event, and which
//! devices are XTEST ones.

use offhand_core::error::{Error, ErrorCode};
use x11rb::errors::ConnectionError;
use x11rb::protocol::xinput::{self, ConnectionExt as _, DeviceId};
use x11rb::protocol::xproto::ConnectionExt as _;

use crate::x11::{Desktop, lost};

/// The error for a request the server did not take.
pub(crate) fn unasked(error: ConnectionError) -> Error {
    if matches!(error, ConnectionError::UnsupportedExtension) {
        return Error::new(
            ErrorCode::Unsupported,
            "this X server has no XInput extension, so offhand cannot tell the person's mouse \
             and keyboard from its own input",
        );
    }
    lost(error)
}

/// Checks that the server has XInput 2.1 or later, the first version that
/// names the device behind an input event.
pub(crate) fn need_xi2(own: &Desktop) -> Result<(), Error> {
    let version = own.conn().xinput_xi_query_version(2, 1).map_err(unasked)?;
    let version = version.reply().map_err(lost)?;
    if (version.major_version, version.minor_version) < (2, 1) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "this X server has XInput {}.{} and offhand needs 2.1 or later to tell the \
                 person's input from its own",
                version.major_version, version.minor_version
            ),
        ));
    }
    Ok(())
}

/// The devices of the server that are XTEST ones: the ones every program
/// that posts input with XTEST, offhand's own posts included, makes events
/// through.
pub(crate) fn xtest_devices(own: &Desktop) -> Result<Vec<DeviceId>, Error> {
    let conn = own.conn();
    // An atom the server never made names no property on any device.
    let atom = conn.intern_atom(true, b"XTEST Device").map_err(lost)?;
    let atom = atom.reply().map_err(lost)?.atom;
    let devices = conn
        .xinput_xi_query_device(xinput::Device::ALL)
        .map_err(lost)?;
    let mut xtest = Vec::new();
    for device in devices.reply().map_err(lost)?.infos {
        let listed = conn
            .xinput_xi_list_properties(device.deviceid)
            .map_err(lost)?;
        if listed.reply().map_err(lost)?.properties.contains(&atom) {
            xtest.push(device.deviceid);
        }
    }
    Ok(xtest)
}

/// The input devices the server had at one moment, which of them are
/// masters and which slaves, and what a button event must show to count as
/// a person's.
///
/// X cannot say who made an event, only through which device. A device
/// that was there when the question opened, a slave pointer attached to
/// the master pointer the event came through, and not an XTEST one, is
/// taken to be the person's: a mouse. What this cannot tell is a program
/// that posts through XTEST *naming* such a device, which makes an event
/// the server gives that device's own (see `dialog`).
pub(crate) struct Devices {
    /// Each device: its id, its kind and the master it is attached to.
    known: Vec<(DeviceId, xinput::DeviceType, DeviceId)>,
    /// The atom of the property that every XTEST device carries.
    xtest: u32,
}

impl Devices {
    /// The devices the server has now.
    pub(crate) fn record(own: &Desktop) -> Result<Self, Error> {
        let conn = own.conn();
        let asked = conn.intern_atom(true, b"XTEST Device").map_err(lost)?;
        let xtest = asked.reply().map_err(lost)?.atom;
        let devices = conn.xinput_xi_query_device(xinput::Device::ALL);
        let infos = devices.map_err(lost)?.reply().map_err(lost)?.infos;
        let known = infos
            .iter()
            .map(|device| (device.deviceid, device.type_, device.attachment))
            .collect();
        Ok(Self { known, xtest })
    }

    /// Whether a button event that came through the master `deviceid`
    /// from the device `source` is a person's. The server is asked again
    /// now, for the device and its properties, and anything that does not
    /// hold is a no.
    pub(crate) fn person(&self, own: &Desktop, deviceid: DeviceId, source: DeviceId) -> bool {
        use xinput::DeviceType as Kind;
        let known = |id: DeviceId| self.known.iter().find(|one| one.0 == id).map(|one| one.1);
        // It was there when the question opened, as a slave pointer, and
        // its master was as well.
        if known(source) != Some(Kind::SLAVE_POINTER)
            || known(deviceid) != Some(Kind::MASTER_POINTER)
        {
            return false;
        }
        let conn = own.conn();
        let now = conn
            .xinput_xi_query_device(source)
            .ok()
            .and_then(|c| c.reply().ok());
        let Some(now) = now.and_then(|reply| reply.infos.into_iter().next()) else {
            return false;
        };
        // Now it is a slave pointer, attached to the master the event
        // came through, and it is no XTEST device.
        let listed = conn
            .xinput_xi_list_properties(source)
            .ok()
            .and_then(|c| c.reply().ok());
        now.deviceid == source
            && now.type_ == Kind::SLAVE_POINTER
            && now.attachment == deviceid
            && listed.is_some_and(|listed| !listed.properties.contains(&self.xtest))
    }
}
