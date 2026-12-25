//! The token a client sends with every request, and the file it is kept in.
//!
//! offhand makes it once, of random bytes of the system, and takes the same
//! one at every start, so that a client is set up once. Deleting the file
//! makes a new one. It is in no argument, no output and no error, and no type
//! that holds it can be printed.
//!
//! The file is the person's own: on Linux and macOS its mode says so, and one
//! that others can open is refused. On Windows what is in the home folder is
//! the person's alone already.

use std::fs::{self, File, OpenOptions};
use std::hint::black_box;
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::Path;

use offhand_core::error::{Error, ErrorCode};

/// Fills a buffer with random bytes of the system.
pub type Random<'a> = &'a dyn Fn(&mut [u8]) -> Result<(), Error>;

/// How many random bytes the token is made of, and the id of a session.
const BYTES: usize = 32;

/// The token as a client sends it: small letters and digits. It has no
/// `Debug`, so nothing prints it.
pub struct Token(String);

impl Token {
    /// Whether `sent` is the token, in a time that does not say how much of
    /// it is right.
    pub fn is(&self, sent: &str) -> bool {
        let (own, sent) = (self.0.as_bytes(), sent.as_bytes());
        if own.len() != sent.len() {
            return false;
        }
        let differs = own
            .iter()
            .zip(sent)
            .fold(0, |differs, (own, sent)| black_box(differs | (own ^ sent)));
        black_box(differs) == 0
    }

    #[cfg(test)]
    pub fn new(text: &str) -> Self {
        Self(text.to_owned())
    }
}

/// A name nobody can guess, in hex.
pub fn name(random: Random<'_>) -> Result<String, Error> {
    let mut bytes = [0_u8; BYTES];
    random(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The token in the file at `path`, which is made with a new one when it is
/// not there.
pub fn of(path: &Path, random: Random<'_>) -> Result<Token, Error> {
    let fault = |why: String| {
        let message = format!("the token file {} (mcp.token_file) {why}", path.display());
        Error::new(ErrorCode::Io, message)
    };
    let failed = |error: std::io::Error| fault(format!("cannot be used: {error}"));
    match File::open(path) {
        Ok(file) => read(file).map_err(fault),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let folder = path.parent().unwrap_or(Path::new(""));
            crate::agents::make(folder)?;
            let token = name(random)?;
            write(path, &token).map_err(failed)?;
            Ok(Token(token))
        }
        Err(error) => Err(failed(error)),
    }
}

/// Writes it whole to a new file that nobody else can open.
fn write(path: &Path, token: &str) -> std::io::Result<()> {
    let mut made = OpenOptions::new();
    // One that came meanwhile is another offhand's, and is left alone.
    made.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut made, 0o600);
    let written = made.open(path).and_then(|mut file| {
        file.write_all(token.as_bytes())?;
        file.sync_all()
    });
    if written
        .as_ref()
        .is_err_and(|error| error.kind() != ErrorKind::AlreadyExists)
    {
        // Half a token would be refused at every start from here on.
        _ = fs::remove_file(path);
    }
    written
}

/// The token in `file`, or why there is none to trust, in words that hold
/// nothing of the file.
fn read(file: File) -> Result<Token, String> {
    private(&file)?;
    let mut text = String::new();
    let most = u64::try_from(BYTES * 2 + 16).unwrap_or(u64::MAX);
    let read = file.take(most).read_to_string(&mut text);
    read.map_err(|error| format!("cannot be read: {error}"))?;
    let token = text.trim();
    let made_here =
        token.len() == BYTES * 2 && (token.bytes()).all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
    if made_here {
        return Ok(Token(token.to_owned()));
    }
    Err("holds no token that offhand made; delete it and offhand makes a new one".to_owned())
}

#[cfg(unix)]
fn private(file: &File) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;
    let held = file.metadata();
    let held = held.map_err(|error| format!("cannot be read: {error}"))?;
    if !held.is_file() {
        return Err("is no file".to_owned());
    }
    if held.permissions().mode() & 0o077 == 0 {
        return Ok(());
    }
    Err(
        "can be opened by others than you, so the token in it is not yours alone; delete it and \
         offhand makes a new one"
            .to_owned(),
    )
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "elsewhere it can fail")]
fn private(_: &File) -> Result<(), String> {
    Ok(())
}
