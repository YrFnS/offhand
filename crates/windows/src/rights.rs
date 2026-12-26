//! Who may open by its name what offhand makes.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::core::{HSTRING, Result};

/// What `make` gives, called with the rights that `sddl` says.
pub(crate) fn with_rights<T>(
    sddl: &str,
    make: impl FnOnce(&SECURITY_ATTRIBUTES) -> T,
) -> Result<T> {
    let mut rights = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the text ends in a zero and outlives the call, and the pointer
    // is to `rights`, which the call fills.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(sddl),
            SDDL_REVISION_1,
            &raw mut rights,
            None,
        )
    }?;
    let made = make(&SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: rights.0,
        bInheritHandle: false.into(),
    });
    // SAFETY: the descriptor is freed once, as the call that made it asks.
    _ = unsafe { LocalFree(Some(HLOCAL(rights.0))) };
    Ok(made)
}
