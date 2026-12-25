//! The folder one desktop of offhand's own keeps its sockets and its key in,
//! and what tells the programs started there from the person's.
//!
//! The folder is new for each desktop, only its user can look into it, and
//! the programs started there have it as `XDG_RUNTIME_DIR`. That matters
//! twice. The accessibility bus listens at a fixed name in that folder, and
//! a second one in the person's takes the name from theirs. And a program
//! that looks for its own running copy, or for a Wayland display, looks
//! there, and must not find the person's.
//!
//! It is taken away at the end, file by file. A program can mount a file
//! system in it, as the file service of GNOME mounts the person's network
//! folders, so nothing on another device than the folder itself is touched.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, io, process};

/// What the name of each such folder starts with; the id of the process that
/// made it follows, and the number of its desktop.
const NAMED: &str = "offhand-desktop-";
/// The kind of key the X server asks of each program that connects.
const KIND: &[u8] = b"MIT-MAGIC-COOKIE-1";
/// How long such a key is, in bytes.
const KEY: usize = 16;
/// The family of an entry of a key file that is good for any computer.
const ANY_COMPUTER: u16 = 0xFFFF;
/// How many folders deep the sweep goes; what is deeper stays.
const DEPTH: usize = 8;

/// How many desktops this process has made, so that each has its own name.
static MADE: AtomicU32 = AtomicU32::new(0);

/// The folder of one desktop. It is gone once this is dropped.
pub(crate) struct Room {
    folder: PathBuf,
    /// What the programs started here hold in the variable `marked::NAME`,
    /// with more after it: no other desktop of this computer has it.
    pub(crate) mark: String,
    /// The key of the X server, new for each desktop.
    key: Vec<u8>,
}

impl Room {
    /// Makes the folder, beside the person's own of the kind.
    pub(crate) fn make() -> io::Result<Self> {
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let mark = format!("{NAMED}{}-{made}", process::id());
        let runtime = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let beside = runtime.filter(|folder| folder.is_absolute() && folder.is_dir());
        let beside = beside.unwrap_or_else(env::temp_dir);
        left_behind(&beside);
        let folder = beside.join(&mark);
        let mut key = vec![0; KEY];
        File::open("/dev/urandom")?.read_exact(&mut key)?;
        // One that is there already is somebody else's, and fails.
        DirBuilder::new().mode(0o700).create(&folder)?;
        let room = Self { folder, mark, key };
        let mut file = OpenOptions::new();
        let mut file = file
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(room.key_file())?;
        file.write_all(&entry(&room.key))?;
        Ok(room)
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// The key file, which the server reads, and every program that
    /// connects to it (`XAUTHORITY`).
    pub(crate) fn key_file(&self) -> PathBuf {
        self.folder.join("key")
    }

    /// The kind of key the server takes, and the key.
    pub(crate) fn key(&self) -> (Vec<u8>, Vec<u8>) {
        (KIND.to_vec(), self.key.clone())
    }

    /// The socket of the session bus of this desktop.
    pub(crate) fn bus(&self) -> PathBuf {
        self.folder.join("bus")
    }

    /// The address of that socket, as D-Bus writes one: a byte that is no
    /// letter, digit or one of a few signs is a `%` and two hex digits.
    pub(crate) fn bus_address(&self) -> String {
        address(&self.bus())
    }

    /// What the X server says while it starts.
    pub(crate) fn server_log(&self) -> PathBuf {
        self.folder.join("server.log")
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        if let Ok(folder) = fs::symlink_metadata(&self.folder) {
            sweep(&self.folder, folder.dev(), DEPTH);
        }
    }
}

/// The D-Bus address of the Unix socket `file`.
pub(crate) fn address(file: &Path) -> String {
    let mut address = "unix:path=".to_owned();
    for &byte in file.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"-_/.*".contains(&byte) {
            address.push(byte.into());
        } else {
            address.push_str(&format!("%{byte:02x}"));
        }
    }
    address
}

/// The one entry of a key file, as libXau reads it: good for any computer
/// and any display, since the server chooses its number after it has read
/// the file.
pub(crate) fn entry(key: &[u8]) -> Vec<u8> {
    let mut entry = ANY_COMPUTER.to_be_bytes().to_vec();
    for part in [&[][..], &[], KIND, key] {
        let length = u16::try_from(part.len()).unwrap_or_default();
        entry.extend(length.to_be_bytes());
        entry.extend(&part[..length.into()]);
    }
    entry
}

/// Takes away the folders in `beside` of an offhand that was killed: this
/// user's, and named after a process that is no more.
pub(crate) fn left_behind(beside: &Path) {
    let user = fs::metadata("/proc/self").map(|own| own.uid()).ok();
    for found in fs::read_dir(beside).into_iter().flatten().flatten() {
        let name = found.file_name();
        let of = name.to_str().and_then(|name| name.strip_prefix(NAMED));
        let of = of.and_then(|of| of.split_once('-')).map(|(id, _)| id);
        let Some(id) = of.and_then(|id| id.parse::<u32>().ok()) else {
            continue;
        };
        // Not what a link leads to, and nothing another user put there.
        if let Ok(kind) = fs::symlink_metadata(found.path())
            && kind.is_dir()
            && Some(kind.uid()) == user
            && !Path::new("/proc").join(id.to_string()).exists()
        {
            sweep(&found.path(), kind.dev(), DEPTH);
        }
    }
}

/// Takes `folder` away with what is in it on the device `device`. What
/// cannot be taken away stays, and so do the folders around it.
pub(crate) fn sweep(folder: &Path, device: u64, depth: usize) {
    for found in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = found.path();
        match fs::symlink_metadata(&path) {
            Ok(kind) if kind.dev() != device => {}
            Ok(kind) if kind.is_dir() => {
                if depth > 0 {
                    sweep(&path, device, depth - 1);
                }
            }
            Ok(_) => _ = fs::remove_file(&path),
            Err(_) => {}
        }
    }
    _ = fs::remove_dir(folder);
}
