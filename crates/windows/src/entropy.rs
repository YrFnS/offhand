//! Random bytes for a secret, from the generator of Windows.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

/// Fills `bytes` with random ones, or fails and leaves them for nothing.
pub fn random(bytes: &mut [u8]) -> Result<(), Error> {
    // SAFETY: the call writes inside `bytes` and nowhere else. No algorithm
    // is given, as the flag for the system's own generator asks for.
    let filled = unsafe { BCryptGenRandom(None, bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    filled.ok().map_err(|error| {
        let message = format!("Windows gave no random bytes: {}", error.message());
        Error::new(ErrorCode::Io, message)
    })
}
