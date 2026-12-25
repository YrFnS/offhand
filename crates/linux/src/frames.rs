//! Where the packets of an X server begin and end in the bytes it sends.
//! x11rb sets aside as much memory as the head of a packet says, up to 16
//! GiB, before it reads the rest, so the head is looked at first
//! (`local`). The wait for a packet is counted from its start here too: a
//! server that sends one a byte at a time is not waited for again at each.

/// How many bytes from the start of a packet say how long it is.
const HEAD: usize = 8;
/// The length of every packet but the first, and more where its head says.
const LEAST: usize = 32;

/// The packets seen so far, of which the last may not be whole.
#[derive(Debug, Default)]
pub(crate) struct Frames {
    /// The first packet, which answers the setup, has come whole.
    set_up: bool,
    head: [u8; HEAD],
    /// How much of the head has come.
    got: usize,
    /// How much of the packet is still to come after its head.
    left: usize,
}

impl Frames {
    /// Whether a part of a packet has come and the rest has not.
    pub(crate) const fn midway(&self) -> bool {
        self.got > 0
    }

    /// Goes past `bytes`, which come next, and says whether a packet ended
    /// in them. Fails with the length of a packet of more than `most` bytes.
    pub(crate) fn pass(&mut self, mut bytes: &[u8], most: usize) -> Result<bool, u64> {
        let mut ended = false;
        while !bytes.is_empty() {
            if self.got < HEAD {
                let more = bytes.len().min(HEAD - self.got);
                self.head[self.got..self.got + more].copy_from_slice(&bytes[..more]);
                self.got += more;
                bytes = &bytes[more..];
                if self.got < HEAD {
                    break;
                }
                let whole = self.length();
                let fits = usize::try_from(whole).ok().filter(|&whole| whole <= most);
                self.left = fits.ok_or(whole)? - HEAD;
            }
            let more = bytes.len().min(self.left);
            self.left -= more;
            bytes = &bytes[more..];
            if self.left == 0 {
                (self.got, self.set_up, ended) = (0, true, true);
            }
        }
        Ok(ended)
    }

    /// How long the packet is that has this head. Lengths are counted in
    /// four bytes, in the order of this computer, which offhand asked for.
    fn length(&self) -> u64 {
        const REPLY: u8 = 1;
        const GENERIC_EVENT: u8 = 35;
        let [kind, _, _, _, a, b, c, d] = self.head;
        if !self.set_up {
            return HEAD as u64 + 4 * u64::from(u16::from_ne_bytes([c, d]));
        }
        let more = if kind == REPLY || kind & 0x7f == GENERIC_EVENT {
            u32::from_ne_bytes([a, b, c, d])
        } else {
            0
        };
        LEAST as u64 + 4 * u64::from(more)
    }
}
