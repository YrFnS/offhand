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
