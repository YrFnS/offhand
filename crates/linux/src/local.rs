//! The one way offhand reaches an X server or a D-Bus bus: a Unix socket of
//! this computer. Nothing here can open a connection to another one, and no
//! other file of the crate opens a connection at all. Every wait on the
//! socket ends when the limit the caller gives has passed, so a server that
//! stops answering costs one such wait and not the command.

use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use x11rb::rust_connection::{PollMode, Stream};
use x11rb::utils::RawFdContainer;

/// How much `poll` reads ahead at most; the size of the buffer x11rb reads
/// into.
const AHEAD: usize = 4096;

/// A connection to the Unix socket of an X server, as x11rb's stream.
///
/// x11rb waits in `poll`, for as long as it takes, and expects `read` and
/// `write` never to wait. std has no call that only waits for a socket, so
/// here the socket itself waits, up to the limit: `poll` reads ahead what
/// the server sent and `read` hands that out, and `write` waits for room.
pub(crate) struct Local {
    stream: UnixStream,
    /// What `poll` read and `read` has not handed out yet.
    ahead: RefCell<Vec<u8>>,
    /// Whether the server closed the connection.
    closed: Cell<bool>,
    limit: Duration,
}

impl Local {
    /// Connects to the socket file `path`, or, when no such file is there,
    /// to the abstract socket of the same name, which an X server on Linux
    /// may listen on as well. Each later wait for the server ends after
    /// `limit`.
    // shortcut: the connecting itself has no limit, and waits for as long
    // as the server's queue of new connections is full; bound it once std
    // can connect a Unix socket with a limit.
    pub(crate) fn open(path: &Path, limit: Duration) -> Result<Self> {
        // By address, and not by the call that x11rb's own ways to a server
        // share their name with, which no file may name (`network_rules`).
        let stream = match UnixStream::connect_addr(&SocketAddr::from_pathname(path)?) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let named = SocketAddr::from_abstract_name(path.as_os_str().as_bytes())?;
                // No file and no abstract socket: the file is the one a
                // person can look for.
                UnixStream::connect_addr(&named).map_err(|_| error)?
            }
            opened => opened?,
        };
        stream.set_read_timeout(Some(limit))?;
        stream.set_write_timeout(Some(limit))?;
        Ok(Self {
            stream,
            ahead: RefCell::new(Vec::new()),
            closed: Cell::new(false),
            limit,
        })
    }

    /// `call` made again for as long as a signal cuts it short, with the
    /// error of a wait that reached the limit put in words.
    fn waited(&self, mut call: impl FnMut() -> Result<usize>) -> Result<usize> {
        loop {
            match call() {
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                done => return done.map_err(|error| late(error, self.limit)),
            }
        }
    }
}

/// `error` with a wait that reached `limit` put in words.
fn late(error: Error, limit: Duration) -> Error {
    if !matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
        return error;
    }
    let waited = limit.as_millis();
    Error::new(
        ErrorKind::TimedOut,
        format!("no answer within {waited} ms (limits.request_millis)"),
    )
}

impl Stream for Local {
    fn poll(&self, mode: PollMode) -> Result<()> {
        // Before a write there is nothing to wait for: the write waits.
        if mode.writable() || self.closed.get() || !self.ahead.borrow().is_empty() {
            return Ok(());
        }
        let mut read = vec![0; AHEAD];
        let count = self.waited(|| (&self.stream).read(&mut read))?;
        read.truncate(count);
        self.closed.set(count == 0);
        *self.ahead.borrow_mut() = read;
        Ok(())
    }

    fn read(&self, buf: &mut [u8], _: &mut Vec<RawFdContainer>) -> Result<usize> {
        let mut ahead = self.ahead.borrow_mut();
        if ahead.is_empty() {
            // A closed connection reads as its end, and one with nothing
            // read ahead as nothing to read yet.
            return if self.closed.get() {
                Ok(0)
            } else {
                Err(ErrorKind::WouldBlock.into())
            };
        }
        let count = buf.len().min(ahead.len());
        buf[..count].copy_from_slice(&ahead[..count]);
        ahead.drain(..count);
        Ok(count)
    }

    fn write(&self, buf: &[u8], fds: &mut Vec<RawFdContainer>) -> Result<usize> {
        if !fds.is_empty() {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "offhand passes no file to the X server",
            ));
        }
        self.waited(|| (&self.stream).write(buf))
    }
}

/// A Unix socket of this computer, as the address of a bus names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Door {
    /// The file it listens at.
    File(PathBuf),
    /// Its abstract name, which is no file.
    Abstract(Vec<u8>),
}

/// A connection to the Unix socket of a D-Bus bus, written to and read
/// from in turn. Each wait on it ends after the limit it was opened with.
pub(crate) struct Wire {
    /// Reads ahead, so that a run of short answers costs one read.
    stream: BufReader<UnixStream>,
    limit: Duration,
}

impl Wire {
    /// Connects to the socket `door` names, and to no other.
    // shortcut: the connecting itself has no limit, as in `Local::open`.
    pub(crate) fn open(door: &Door, limit: Duration) -> Result<Self> {
        let named = match door {
            Door::File(path) => SocketAddr::from_pathname(path)?,
            Door::Abstract(name) => SocketAddr::from_abstract_name(name)?,
        };
        let stream = UnixStream::connect_addr(&named)?;
        stream.set_read_timeout(Some(limit))?;
        stream.set_write_timeout(Some(limit))?;
        Ok(Self {
            stream: BufReader::new(stream),
            limit,
        })
    }

    /// Writes all of `bytes`.
    pub(crate) fn send(&mut self, bytes: &[u8]) -> Result<()> {
        let written = self.stream.get_mut().write_all(bytes);
        written.map_err(|error| late(error, self.limit))
    }

    /// Reads until `into` is full. A bus that closed first is an error.
    pub(crate) fn fill(&mut self, into: &mut [u8]) -> Result<()> {
        let read = self.stream.read_exact(into);
        read.map_err(|error| late(error, self.limit))
    }

    /// Reads one line of at most `most` bytes, without the line break that
    /// ends it.
    pub(crate) fn line(&mut self, most: u64) -> Result<String> {
        let mut line = Vec::new();
        let read = (&mut self.stream).take(most).read_until(b'\n', &mut line);
        read.map_err(|error| late(error, self.limit))?;
        if line.pop() != Some(b'\n') {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "the bus sent no whole line",
            ));
        }
        Ok(String::from_utf8_lossy(&line).trim_end().to_owned())
    }
}
