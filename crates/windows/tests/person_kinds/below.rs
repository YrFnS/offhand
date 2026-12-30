//! A second copy of this test program at medium integrity, which a test that
//! runs as administrator starts, so that an offhand in it is below a window
//! of the test's. Part of `person_kinds`.
//!
//! On GitHub's runner a job runs as administrator, and Windows asks nobody
//! before it elevates there, so nothing that the job starts is below
//! anything else. The way to a process that is: a restricted token of the
//! test's own, with its integrity level set to medium, given to
//! `CreateProcessAsUserW`. A restricted token of the caller's own takes no
//! privilege that an administrator lacks, which a plain copy of its token
//! did on one of the computers of agent-desktop's probes (commit 433a9ca,
//! `probes/windows/FINDINGS.md`, rows A19-4 and A24-4, and route D of
//! `probes/windows/24-fixture-e2e/02-split-integrity-staging.ps1`). The copy
//! reads its own level before it does anything: that a start worked says
//! nothing of the level it got (row A9-1 there).
//!
//! What is not as with a program a person started without elevation: the
//! token still has the group of administrators switched on. Windows blocks
//! input and messages by the integrity level alone.

use std::os::windows::ffi::OsStrExt;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Security::{
    CreateRestrictedToken, CreateWellKnownSid, DISABLE_MAX_PRIVILEGE, GetSidSubAuthority,
    GetSidSubAuthorityCount, GetTokenInformation, PSID, SID_AND_ATTRIBUTES, SetTokenInformation,
    TOKEN_ALL_ACCESS, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel, WinMediumLabelSid,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, GetCurrentProcess,
    OpenProcessToken, PROCESS_INFORMATION, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
};
use windows::core::{PCWSTR, PWSTR};

/// The integrity level of a program a person starts, and of one run as
/// administrator.
pub const MEDIUM: u32 = 0x2000;
pub const HIGH: u32 = 0x3000;
/// What marks the one group of a token that is its integrity level
/// (`SE_GROUP_INTEGRITY`).
const INTEGRITY: u32 = 0x20;

/// A token, closed when dropped.
struct Token(HANDLE);

impl Drop for Token {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by this module and is closed once.
        _ = unsafe { CloseHandle(self.0) };
    }
}

/// The integrity level of this process: the last number of the label its
/// token has. None when Windows will not say.
pub fn integrity() -> Option<u32> {
    let mut token = HANDLE::default();
    // SAFETY: the first call takes nothing and gives a handle that is good
    // for the life of this process; `token` is a live place for the one
    // handle the second writes.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }.ok()?;
    let token = Token(token);
    // A label is a pointer to a SID and after it the SID, of 68 bytes at
    // most: 128 bytes hold both, aligned as the pointer needs.
    let mut label = [0_u64; 16];
    let (place, size) = (label.as_mut_ptr().cast(), size_of_val(&label) as u32);
    let mut written = 0_u32;
    // SAFETY: `token` may be queried, `place` points to `size` live bytes,
    // and `written` is a live `u32`.
    unsafe {
        GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            Some(place),
            size,
            &raw mut written,
        )
    }
    .ok()?;
    // SAFETY: the call succeeded, so `label` begins with a
    // `TOKEN_MANDATORY_LABEL` whose pointer is to a valid SID inside the same
    // buffer, which is alive. The count is that SID's own, so the last
    // sub-authority asked for is inside it.
    unsafe {
        let sid = (*label.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let last = u32::from(*GetSidSubAuthorityCount(sid)).checked_sub(1)?;
        Some(*GetSidSubAuthority(sid, last))
    }
}

/// This program's environment with `name` set to `value`, as Windows takes
/// one: each `name=value` ends in a zero, and the last of them in two.
fn environment(name: &str, value: &str) -> Vec<u16> {
    let own = std::env::vars_os().filter(|(key, _)| key != name);
    let mut block = Vec::new();
    for (key, value) in own.chain([(name.into(), value.into())]) {
        block.extend(key.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}

/// The copy, ended when dropped if it still runs.
pub struct Below(PROCESS_INFORMATION);

impl Below {
    /// Starts this test program again at medium integrity, to run its
    /// ignored test `test` alone, with `name` set to `value` in its
    /// environment. It has no console: what it has to say it writes to a
    /// file. Fails with what Windows said.
    pub fn start(test: &str, (name, value): (&str, &str)) -> Result<Self, String> {
        let said = |what: &'static str| {
            move |error: windows::core::Error| format!("{what}: {}", error.message())
        };
        let mut own = HANDLE::default();
        // SAFETY: as in `integrity`.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &raw mut own) }
            .map_err(said("the test's own token was not opened"))?;
        let own = Token(own);
        let mut lower = HANDLE::default();
        // SAFETY: `own` is an open token, no list is given, and `lower` is
        // a live place for the handle the call writes.
        unsafe {
            CreateRestrictedToken(
                own.0,
                DISABLE_MAX_PRIVILEGE,
                None,
                None,
                None,
                &raw mut lower,
            )
        }
        .map_err(said("no restricted token was made"))?;
        let lower = Token(lower);

        // The SID of the medium level, of 68 bytes at most.
        let mut sid = [0_u32; 17];
        let mut size = size_of_val(&sid) as u32;
        let medium = PSID(sid.as_mut_ptr().cast());
        // SAFETY: `medium` points to `size` live bytes, into which the call
        // writes a SID no longer than that, and its length into `size`.
        unsafe { CreateWellKnownSid(WinMediumLabelSid, None, Some(medium), &raw mut size) }
            .map_err(said("Windows gave no SID of the medium level"))?;
        let label = TOKEN_MANDATORY_LABEL {
            Label: SID_AND_ATTRIBUTES {
                Sid: medium,
                Attributes: INTEGRITY,
            },
        };
        let length = size_of::<TOKEN_MANDATORY_LABEL>() as u32 + size;
        // SAFETY: `label` is what this class of information takes, and the
        // SID it points to is alive. The length is the one Windows asks for:
        // that of the structure and of the SID.
        unsafe {
            SetTokenInformation(
                lower.0,
                TokenIntegrityLevel,
                (&raw const label).cast(),
                length,
            )
        }
        .map_err(said("the token's integrity level was not set"))?;

        let this = std::env::current_exe().map_err(|error| error.to_string())?;
        let line = format!(
            "\"{}\" --ignored --exact --nocapture {test}",
            this.display()
        );
        let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let block = environment(name, value);
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut made = PROCESS_INFORMATION::default();
        // SAFETY: `lower` is an open primary token. The command line ends
        // in a zero and the environment in two, and both outlive the call,
        // which may write to the line and to `made`; `startup` says its own
        // size. The process inherits no handle.
        unsafe {
            CreateProcessAsUserW(
                Some(lower.0),
                PCWSTR::null(),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
                Some(block.as_ptr().cast()),
                PCWSTR::null(),
                &raw const startup,
                &raw mut made,
            )
        }
        .map_err(said("the copy was not started"))?;
        Ok(Self(made))
    }

    /// Whether it ended by itself within `wait`.
    pub fn ended_within(&self, wait: Duration) -> bool {
        let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: the handle is open until this is dropped.
        unsafe { WaitForSingleObject(self.0.hProcess, millis) == WAIT_OBJECT_0 }
    }
}

impl Drop for Below {
    fn drop(&mut self) {
        // SAFETY: both handles came from `CreateProcessAsUserW`, name the
        // process this test started and no other, and are closed once,
        // here. Ending a process that has ended fails and does nothing.
        unsafe {
            _ = TerminateProcess(self.0.hProcess, 1);
            WaitForSingleObject(self.0.hProcess, 5000);
            _ = CloseHandle(self.0.hThread);
            _ = CloseHandle(self.0.hProcess);
        }
    }
}
