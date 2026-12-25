//! The keys offhand keeps for the person in Windows' Credential Manager.
//!
//! Each is a generic credential of the person's account on this computer,
//! called `offhand:` and the place its key goes to, which is where the person
//! finds it under "Windows Credentials". No other credential is looked at.
//! Windows keeps it encrypted for that account, and gives it to any program
//! that runs as the person.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW,
    CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{HSTRING, PWSTR};

/// Credential Manager, asked for offhand's own credentials.
#[derive(Default)]
pub struct KeyStore(());

/// What the credential for `place` is called.
fn name(place: &str) -> HSTRING {
    HSTRING::from(format!("offhand:{place}"))
}

fn failed(to: &str, error: &windows::core::Error) -> Error {
    let message = format!("Credential Manager could not {to}: {}", error.message());
    Error::new(ErrorCode::Io, message)
}

fn is_none(error: &windows::core::Error) -> bool {
    error.code() == ERROR_NOT_FOUND.to_hresult()
}

/// A credential that Windows gave, until it is dropped.
struct Given(*mut CREDENTIALW);

impl Drop for Given {
    fn drop(&mut self) {
        // SAFETY: `CredReadW` gave the pointer for its caller to free with
        // this call, which happens once, and nothing reads it afterwards.
        unsafe { CredFree(self.0.cast_const().cast()) };
    }
}

impl KeyStore {
    /// The key for `place`, or none when none is stored.
    pub fn key(&mut self, place: &str) -> Result<Option<String>, Error> {
        let mut given = std::ptr::null_mut();
        // SAFETY: the name ends in a zero and outlives the call, and the
        // pointer is to `given`, which the call fills when it succeeds.
        let read = unsafe { CredReadW(&name(place), CRED_TYPE_GENERIC, None, &raw mut given) };
        match read {
            Err(error) if is_none(&error) => return Ok(None),
            Err(error) => return Err(failed("read the key", &error)),
            Ok(()) => {}
        }
        let given = Given(given);
        // SAFETY: the call succeeded, so the pointer is to a credential, which
        // stays until `given` is dropped.
        let held = unsafe { &*given.0 };
        let bytes = if held.CredentialBlob.is_null() {
            &[]
        } else {
            // SAFETY: the credential says that this many bytes are there, and
            // they stay for as long as it does.
            unsafe {
                std::slice::from_raw_parts(held.CredentialBlob, held.CredentialBlobSize as usize)
            }
        };
        // The error holds none of it.
        let key = std::str::from_utf8(bytes)
            .map_err(|_| Error::new(ErrorCode::Io, "the stored key is no text"))?;
        Ok(Some(key.to_owned()))
    }

    /// Stores `key` for `place`, in the place of one that is there.
    pub fn store(&mut self, place: &str, key: &str) -> Result<(), Error> {
        let (name, user) = (name(place), HSTRING::from("offhand"));
        let mut bytes = key.as_bytes().to_vec();
        let length = u32::try_from(bytes.len()).ok();
        let Some(length) = length.filter(|length| *length <= CRED_MAX_CREDENTIAL_BLOB_SIZE) else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                format!(
                    "Credential Manager keeps a key of at most {CRED_MAX_CREDENTIAL_BLOB_SIZE} \
                     bytes"
                ),
            ));
        };
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_ptr().cast_mut()),
            CredentialBlobSize: length,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(user.as_ptr().cast_mut()),
            ..Default::default()
        };
        // SAFETY: the two names end in a zero, the bytes are as many as the
        // credential says, and all three outlive the call, which reads them
        // and changes none. Every other field is zero, which each allows: no
        // comment, no attributes and no alias.
        let written = unsafe { CredWriteW(&raw const credential, 0) };
        written.map_err(|error| failed("store the key", &error))
    }

    /// Removes the key for `place`. False when none was stored.
    pub fn remove(&mut self, place: &str) -> Result<bool, Error> {
        // SAFETY: the name ends in a zero and outlives the call.
        match unsafe { CredDeleteW(&name(place), CRED_TYPE_GENERIC, None) } {
            Ok(()) => Ok(true),
            Err(error) if is_none(&error) => Ok(false),
            Err(error) => Err(failed("remove the key", &error)),
        }
    }
}
