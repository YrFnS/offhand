//! The one way offhand reaches an X server or a D-Bus bus: a Unix socket of
//! this computer. Nothing here can open a connection to another one, and no
//! other file of the crate opens a connection at all. Every wait on the
//! socket ends when the limit the caller gives has passed, so a server that
//! stops answering costs one such wait and not the command. What needs many
//! waits, as a picture or the read of a window does, is given a time for
//! all of them (`Over`), so that a server that answers each of them late
//! costs no more than that.

use std::cell::{Cell, RefCell};
use std::io::{BufRead as _, BufReader, Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

use x11rb::rust_connection::{PollMode, Stream};
use x11rb::utils::RawFdContainer;

use crate::frames::Frames;
use crate::over::{Over, late};

/// How much `poll` reads ahead at most; the size of the buffer x11rb reads
/// into.
const AHEAD: usize = 4096;

/// The longest packet of an X server that is read, but for a picture, in
/// bytes. Its head says the length and x11rb sets that much aside before
/// the rest comes, so a faulty server could cost 16 GiB. The longest
/// one offhand asks for is a list of windows, at four bytes each.
const PACKET_MOST: usize = 1024 * 1024;

/// A connection to the socket `named`, or the error of a wait that reached
/// `limit`. std has no call that connects a Unix socket and waits for so
/// long only, and one whose queue of new connections is full lets a caller
/// wait without end, so a thread of its own does it and is left behind then.
fn connected(named: SocketAddr, limit: Duration) -> Result<UnixStream> {
    let (tell, told) = channel();
    // By address, and not by the call that x11rb's own ways to a server
    // share their name with, which no file may name (`network_rules`).
    let work = move || _ = tell.send(UnixStream::connect_addr(&named));
    let name = "offhand connects".to_owned();
    thread::Builder::new().name(name).spawn(work)?;
    told.recv_timeout(limit).map_err(|_| late(limit))?
}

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
    /// Which part of a packet is read.
    frames: RefCell<Frames>,
    /// When the wait for the packet under way is over.
    until: Cell<Option<Instant>>,
    over: Over,
    /// The longest packet that is read now.
    most: Cell<usize>,
}

impl Local {
    /// Connects to the socket file `path`, or, when no such file is there,
    /// to the abstract socket of the same name, which an X server on Linux
    /// may listen on as well. This ends after `limit`, and so does each
    /// later wait for a packet of the server, however its bytes come.
    pub(crate) fn open(path: &Path, limit: Duration) -> Result<Self> {
        let stream = match connected(SocketAddr::from_pathname(path)?, limit) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let named = SocketAddr::from_abstract_name(path.as_os_str().as_bytes())?;
                // No file and no abstract socket: the file is the one a
                // person can look for.
                connected(named, limit).map_err(|_| error)?
            }
            opened => opened?,
        };
        Ok(Self {
            stream,
            ahead: RefCell::new(Vec::new()),
            closed: Cell::new(false),
            limit,
            frames: RefCell::default(),
            until: Cell::new(None),
            over: Over::default(),
            most: Cell::new(PACKET_MOST),
        })
    }

    /// What gives several waits a time for all of them.
    pub(crate) const fn over(&self) -> &Over {
        &self.over
    }

    /// Lets packets of `bytes` bytes through while `work` runs, for a
    /// picture, whose size is known before it is asked for.
    pub(crate) fn with_room<T>(&self, bytes: usize, work: impl FnOnce() -> T) -> T {
        self.most.set(bytes.max(PACKET_MOST));
        let done = work();
        self.most.set(PACKET_MOST);
        done
    }

    /// `call` made again until it is done, with how long it may wait. It is
    /// cut short by a signal, or by the socket's clock a moment too early.
    fn waited(
        &self,
        until: Instant,
        mut call: impl FnMut(Duration) -> Result<usize>,
    ) -> Result<usize> {
        loop {
            match call(self.over.left(until, self.limit)?) {
                Err(error) if WAITED.contains(&error.kind()) => {}
                done => return done,
            }
        }
    }
}

impl Stream for Local {
    fn poll(&self, mode: PollMode) -> Result<()> {
        // Before a write there is nothing to wait for: the write waits.
        if mode.writable() || self.closed.get() || !self.ahead.borrow().is_empty() {
            return Ok(());
        }
        let mut read = vec![0; AHEAD];
        let begun = self.until.get();
        let until = begun.unwrap_or_else(|| Instant::now() + self.limit);
        self.until.set(Some(until));
        let count = self.waited(until, |left| {
            self.stream.set_read_timeout(Some(left))?;
            (&self.stream).read(&mut read)
        })?;
        read.truncate(count);
        self.closed.set(count == 0);
        let mut frames = self.frames.borrow_mut();
        let ended = frames.pass(&read, self.most.get()).map_err(|length| {
            let what = format!("it began a packet of {length} bytes, more than was asked for");
            Error::new(ErrorKind::InvalidData, what)
        })?;
        if ended {
            // The wait for the next one has begun when a part of it is here.
            let next = frames.midway().then(|| Instant::now() + self.limit);
            self.until.set(next);
        }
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
        self.waited(Instant::now() + self.limit, |left| {
            self.stream.set_write_timeout(Some(left))?;
            (&self.stream).write(buf)
        })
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
/// from in turn. All that is read after one `send` comes within the limit
/// the connection was opened with, counted from that `send`: a bus that
/// sends a byte now and then, or more and more that nobody asked for, is
/// given up on at the same moment as one that sends nothing.
pub(crate) struct Wire {
    /// Reads ahead, so that a run of short answers costs one read.
    stream: BufReader<UnixStream>,
    limit: Duration,
    /// When the wait for what the bus says to the last `send` is over.
    until: Instant,
    pub(crate) over: Over,
}

/// What a wait that ended with nothing done says, which is no failure: when
/// it is over is looked at apart.
const WAITED: [ErrorKind; 3] = [
    ErrorKind::Interrupted,
    ErrorKind::WouldBlock,
    ErrorKind::TimedOut,
];

impl Wire {
    /// Connects to the socket `door` names, and to no other, within `limit`.
    pub(crate) fn open(door: &Door, limit: Duration) -> Result<Self> {
        let named = match door {
            Door::File(path) => SocketAddr::from_pathname(path)?,
            Door::Abstract(name) => SocketAddr::from_abstract_name(name)?,
        };
        Ok(Self {
            stream: BufReader::new(connected(named, limit)?),
            limit,
            until: Instant::now() + limit,
            over: Over::default(),
        })
    }

    /// Writes all of `bytes`, and starts the wait for what the bus says
    /// to them, which the writing is a part of.
    pub(crate) fn send(&mut self, mut bytes: &[u8]) -> Result<()> {
        self.until = Instant::now() + self.limit;
        while !bytes.is_empty() {
            let left = self.over.left(self.until, self.limit)?;
            let stream = self.stream.get_mut();
            stream.set_write_timeout(Some(left))?;
            match stream.write(bytes) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(count) => bytes = &bytes[count..],
                Err(error) if WAITED.contains(&error.kind()) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Waits `idle` for the first byte of what comes unasked. False when
    /// none came. What follows it then has the limit of a wait.
    pub(crate) fn waits(&mut self, idle: Duration) -> Result<bool> {
        self.until = Instant::now() + self.limit;
        if !self.stream.buffer().is_empty() {
            return Ok(true);
        }
        self.stream.get_ref().set_read_timeout(Some(idle))?;
        match self.stream.fill_buf() {
            Ok([]) => Err(ErrorKind::UnexpectedEof.into()),
            Ok(_) => Ok(true),
            Err(error) if WAITED.contains(&error.kind()) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Reads until `into` is full, or the wait is over. A bus that closed
    /// first is an error.
    pub(crate) fn fill(&mut self, into: &mut [u8]) -> Result<()> {
        let mut filled = 0;
        while filled < into.len() {
            let left = self.over.left(self.until, self.limit)?;
            // What was read ahead is handed out without a wait.
            if self.stream.buffer().is_empty() {
                self.stream.get_ref().set_read_timeout(Some(left))?;
            }
            match self.stream.read(&mut into[filled..]) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(count) => filled += count,
                // The socket's clock may end a wait a moment before this
                // one does: the check above says when the wait is over.
                Err(error) if WAITED.contains(&error.kind()) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Reads one line of at most `most` bytes, without the line break that
    /// ends it.
    pub(crate) fn line(&mut self, most: usize) -> Result<String> {
        let mut line = Vec::new();
        let mut byte = [0];
        while line.len() < most {
            self.fill(&mut byte)?;
            if byte[0] == b'\n' {
                return Ok(String::from_utf8_lossy(&line).trim_end().to_owned());
            }
            line.push(byte[0]);
        }
        Err(Error::new(
            ErrorKind::InvalidData,
            "the bus sent no whole line",
        ))
    }
}
