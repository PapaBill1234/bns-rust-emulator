//! Fragment packets. C++ source: `src/Server/Packet/FragmentPacket.cpp`.
//!
//! A large packet goes on the wire as a list of frames with the same command.
//! Each frame body is `[total: i32][payload]`.
//!
//! | Frame | `total` |
//! | --- | --- |
//! | Only frame | Payload size (> 0) |
//! | First of many | Sum of all payload sizes (> 0) |
//! | Middle | -1 |
//! | Last of many | 0 |
//!
//! The receiver joins the payloads. A C++ handler reads the joined bytes with
//! a format that starts with `"hi"` (`SetFormat(fmt, 2)` skips the command and
//! `total`).

use thiserror::Error;

/// The largest payload of one fragment frame.
///
/// PDB: `FragmentPacket::FreeSize` (0x38a0) uses a frame of 4000 bytes. The
/// frame has the size (2), the command (2) and `total` (4).
pub const MAX_FRAGMENT_PAYLOAD: usize = 4000 - 8;

/// Why a fragment was refused. The text is the C++ log text.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum FragmentError {
    /// The frame body is shorter than the `total` field.
    // BUG(fixed): 0x25d0: the C++ reads `total` with no size check. Fix: refuse the frame. Client sees: same.
    #[error("FragmentPacketConcatenater::Add() failed, no total field")]
    NoTotal,
    /// The last frame did not make the full size.
    #[error("FragmentPacketConcatenater::Add() failed, Size != total")]
    SizeNotTotal,
    /// A middle frame came before a first frame.
    #[error("FragmentPacketConcatenater::Add() failed, Size = 0")]
    NoFirst,
    /// `total` is below -1.
    #[error("FragmentPacketConcatenater::Add() failed, total < 0")]
    NegativeTotal,
    /// The command changed or the data is larger than the total size.
    #[error("FragmentPacketConcatenater::Add() failed, add failed")]
    AddFailed,
    /// The total size is above the limit of this concatenater.
    // LIFT: safety limit of the Rust port. ❓ The C++ limit of `PacketConcatenateBuffer::Add` is not known.
    #[error("FragmentPacketConcatenater::Add() failed, total over limit")]
    OverLimit,
}

/// Joins the fragments of one session.
///
/// PDB: `FragmentPacketConcatenater` (LobbyGate 0x2510). One object for each
/// session. The buffer is kept between packets, so a warm session does not
/// allocate.
#[derive(Debug)]
pub struct FragmentPacketConcatenater {
    buffer: Vec<u8>,
    command: u16,
    total_size: usize,
    limit: usize,
}

impl Default for FragmentPacketConcatenater {
    fn default() -> Self {
        Self::new(Self::DEFAULT_LIMIT)
    }
}

impl FragmentPacketConcatenater {
    /// The default limit of the joined size.
    pub const DEFAULT_LIMIT: usize = 1 << 20;

    /// Makes an empty concatenater. `limit` is the largest joined size.
    #[must_use]
    pub const fn new(limit: usize) -> Self {
        Self {
            buffer: Vec::new(),
            command: 0,
            total_size: 0,
            limit,
        }
    }

    /// Drops the partial data. PDB: `FragmentPacketConcatenater::Clear` (0x2590).
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.command = 0;
        self.total_size = 0;
    }

    /// PDB: `FragmentPacketConcatenater::check` (0x2810).
    fn check(&mut self, cmd: u16, total: usize, payload: &[u8]) -> Result<(), FragmentError> {
        if self.command == 0 {
            if total > self.limit {
                return Err(FragmentError::OverLimit);
            }
            self.command = cmd;
            self.total_size = total;
        }
        if self.command != cmd || self.total_size < self.buffer.len() + payload.len() {
            return Err(FragmentError::AddFailed);
        }
        Ok(())
    }

    /// Adds one frame. Returns `true` when the packet is complete; read it
    /// with [`Self::payload`] and then call [`Self::clear`].
    ///
    /// On an error the caller must call [`Self::clear`], as the C++ pump does.
    ///
    /// PDB: `FragmentPacketConcatenater::Add` (0x25d0).
    pub fn add(&mut self, cmd: u16, body: &[u8]) -> Result<bool, FragmentError> {
        let Some((head, payload)) = body.split_first_chunk::<4>() else {
            return Err(FragmentError::NoTotal);
        };
        let total = i32::from_le_bytes(*head);
        match total {
            0 => {
                // END_DATA
                self.check(cmd, 0, payload)?;
                self.buffer.extend_from_slice(payload);
                if self.buffer.len() != self.total_size {
                    return Err(FragmentError::SizeNotTotal);
                }
                Ok(true)
            }
            -1 => {
                // MORE_DATA
                if self.buffer.is_empty() {
                    return Err(FragmentError::NoFirst);
                }
                self.check(cmd, 0, payload)?;
                self.buffer.extend_from_slice(payload);
                Ok(false)
            }
            t if t < 0 => Err(FragmentError::NegativeTotal),
            t => {
                // FIRST, or the only frame.
                let total = usize::try_from(t).map_err(|_| FragmentError::NegativeTotal)?;
                let only = payload.len() == total && self.buffer.is_empty();
                self.check(cmd, total, payload)?;
                self.buffer.extend_from_slice(payload);
                Ok(only)
            }
        }
    }

    /// The joined payload. PDB: `PacketConcatenateBuffer::buffer`.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.buffer
    }

    /// The command of the packet in work. 0 when empty.
    #[must_use]
    pub const fn command(&self) -> u16 {
        self.command
    }
}

/// Splits a payload into fragment frames. Each item is `(total, chunk)`; the
/// frame body is `total` (i32) and then `chunk`.
///
/// PDB: `FragmentPacketSplitter::AddBuffer` (0x2280) and `Finalize` (0x23a0).
///
// PARITY: the C++ starts a new frame at a field border. The port cuts at
// `MAX_FRAGMENT_PAYLOAD` bytes. The joined bytes are the same.
pub fn fragments(payload: &[u8]) -> impl Iterator<Item = (i32, &[u8])> {
    let count = payload.len().div_ceil(MAX_FRAGMENT_PAYLOAD).max(1);
    let full = i32::try_from(payload.len()).unwrap_or(i32::MAX);
    (0..count).map(move |i| {
        let start = i * MAX_FRAGMENT_PAYLOAD;
        let end = (start + MAX_FRAGMENT_PAYLOAD).min(payload.len());
        let total = if i == 0 {
            full
        } else if i + 1 == count {
            0
        } else {
            -1
        };
        (total, &payload[start..end])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(total: i32, payload: &[u8]) -> Vec<u8> {
        let mut v = total.to_le_bytes().to_vec();
        v.extend_from_slice(payload);
        v
    }

    #[test]
    fn add_only_frame_is_complete() {
        let mut c = FragmentPacketConcatenater::default();
        assert_eq!(c.add(9, &frame(3, &[1, 2, 3])), Ok(true));
        assert_eq!(c.payload(), &[1, 2, 3]);
        assert_eq!(c.command(), 9);
    }

    #[test]
    fn add_first_more_end_joins() {
        let mut c = FragmentPacketConcatenater::default();
        assert_eq!(c.add(9, &frame(6, &[1, 2])), Ok(false));
        assert_eq!(c.add(9, &frame(-1, &[3, 4])), Ok(false));
        assert_eq!(c.add(9, &frame(0, &[5, 6])), Ok(true));
        assert_eq!(c.payload(), &[1, 2, 3, 4, 5, 6]);
        c.clear();
        assert!(c.payload().is_empty());
    }

    #[test]
    fn add_bad_frames_fail() {
        let mut c = FragmentPacketConcatenater::new(16);
        assert_eq!(c.add(9, &[1, 2]), Err(FragmentError::NoTotal));
        assert_eq!(c.add(9, &frame(-1, &[1])), Err(FragmentError::NoFirst));
        assert_eq!(c.add(9, &frame(-2, &[1])), Err(FragmentError::NegativeTotal));
        assert_eq!(c.add(9, &frame(17, &[1])), Err(FragmentError::OverLimit));
        c.clear();
        assert_eq!(c.add(9, &frame(4, &[1, 2])), Ok(false));
        assert_eq!(c.add(8, &frame(-1, &[3])), Err(FragmentError::AddFailed));
        assert_eq!(c.add(9, &frame(-1, &[3, 4, 5])), Err(FragmentError::AddFailed));
        assert_eq!(c.add(9, &frame(0, &[3])), Err(FragmentError::SizeNotTotal));
    }

    #[test]
    fn fragments_round_trip() {
        for len in [
            0usize,
            1,
            MAX_FRAGMENT_PAYLOAD,
            MAX_FRAGMENT_PAYLOAD + 1,
            3 * MAX_FRAGMENT_PAYLOAD + 7,
        ] {
            let data: Vec<u8> = (0..=250u8).cycle().take(len).collect();
            let mut c = FragmentPacketConcatenater::default();
            let mut done = false;
            for (total, chunk) in fragments(&data) {
                assert!(chunk.len() <= MAX_FRAGMENT_PAYLOAD);
                done = c.add(9, &frame(total, chunk)).unwrap();
            }
            assert!(done, "len {len}");
            assert_eq!(c.payload(), &data[..]);
        }
    }
}
