use crate::frames::Frames;

/// A packet of this kind whose head says that `words` more follow.
fn packet(kind: u8, words: u32) -> Vec<u8> {
    let mut packet = vec![0; 32];
    packet[0] = kind;
    packet[4..8].copy_from_slice(&words.to_ne_bytes());
    packet
}

/// The answer to the setup, with `words` after its head.
fn setup(words: u16) -> Vec<u8> {
    let mut packet = vec![0; 8 + usize::from(words) * 4];
    packet[0] = 1;
    packet[6..8].copy_from_slice(&words.to_ne_bytes());
    packet
}

#[test]
fn packets_are_told_apart_however_the_bytes_come() {
    let mut whole = setup(3);
    let mut ends = vec![whole.len()];
    // A reply, an event whose bytes 4 to 8 say nothing of its length, one
    // that is longer, and an error.
    for (kind, words, more) in [(1, 2, 8), (12, 900, 0), (35 | 0x80, 1, 4), (0, 77, 0)] {
        whole.extend(packet(kind, words));
        whole.extend(vec![9; more]);
        ends.push(whole.len());
    }
    for size in [1, 3, 8, 31, 32, 33, 4096] {
        let (mut frames, mut at) = (Frames::default(), 0);
        for bytes in whole.chunks(size) {
            let passed = at..at + bytes.len();
            at = passed.end;
            let ended = frames.pass(bytes, 1024).expect("short packets");
            let here = ends.iter().any(|end| passed.contains(&(end - 1)));
            assert_eq!(ended, here, "{size} at {at}");
            assert_eq!(frames.midway(), !ends.contains(&at), "{size} at {at}");
        }
    }
}

#[test]
fn a_packet_that_is_too_long_is_known_by_its_first_bytes() {
    let mut frames = Frames::default();
    assert_eq!(frames.pass(&setup(0), 40), Ok(true));
    assert_eq!(frames.pass(&packet(1, 2), 40), Ok(false));
    assert_eq!(frames.pass(&[0; 8], 40), Ok(true));
    assert_eq!(frames.pass(&packet(1, 3)[..8], 40), Err(44));
    let mut frames = Frames::default();
    frames.pass(&setup(0), 40).expect("a short one");
    let most = 32 + 4 * u64::from(u32::MAX);
    assert_eq!(frames.pass(&packet(1, u32::MAX), 1 << 20), Err(most));
}
