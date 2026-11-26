//! Frame lists: the memory form of packets that wait for a send.
//!
// LIFT: no PDB name. The C++ keeps a finished `FragmentPacket` object (world
// list, schedule list, contents rule list) and sends it from each thread. The
// port keeps the frames as plain bytes, so a list can go to another shard in
// a `Msg` and a cached list is one allocation.
//!
//! A frame list is `[len: u16][plain frame]` for each frame. A plain frame is
//! `[cmd: u16][body]`. The fragment frames come from `proto::FragmentPacket`.

use contract::wire::MAX_BODY;
use contract::{Command, Encode, EncodeError, Outbox, SessionId, Writer};
use proto::FragmentPacket;

/// Gives each plain frame of a frame list.
pub(crate) fn frames(mut list: &[u8]) -> impl Iterator<Item = &[u8]> {
    core::iter::from_fn(move || {
        let (len, rest) = list.split_first_chunk::<2>()?;
        let len = usize::from(u16::from_le_bytes(*len));
        let (frame, rest) = rest.split_at_checked(len)?;
        list = rest;
        Some(frame)
    })
}

fn push_plain_frame(list: &mut Vec<u8>, frame: &[u8]) -> Result<(), EncodeError> {
    let len = u16::try_from(frame.len()).map_err(|_| EncodeError::Overflow)?;
    list.extend_from_slice(&len.to_le_bytes());
    list.extend_from_slice(frame);
    Ok(())
}

/// Appends one usual packet to a frame list. On error the list does not change.
pub(crate) fn push_frame<P: Command + Encode + ?Sized>(
    list: &mut Vec<u8>,
    packet: &P,
) -> Result<(), EncodeError> {
    push_frame_with(list, P::CMD, packet)
}

/// The body of a bypass packet: the bytes go to the frame with no change.
struct BypassBody<'a>(&'a [u8]);

impl Encode for BypassBody<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.put(self.0)?;
        Ok(())
    }
}

/// Appends one bypass packet: a command id and a body with no change.
pub(crate) fn push_bypass_frame(list: &mut Vec<u8>, cmd: u16, body: &[u8]) -> Result<(), EncodeError> {
    push_frame_with(list, cmd, &BypassBody(body))
}

/// Appends one usual packet with a given command id.
fn push_frame_with<P: Encode + ?Sized>(list: &mut Vec<u8>, cmd: u16, packet: &P) -> Result<(), EncodeError> {
    let start = list.len();
    list.extend_from_slice(&[0, 0]);
    list.extend_from_slice(&cmd.to_le_bytes());
    let res = packet.encode(&mut Writer::new(list, MAX_BODY));
    let len = u16::try_from(list.len() - start - 2).map_err(|_| EncodeError::Overflow);
    match (res, len, list.get_mut(start..start + 2)) {
        (Ok(()), Ok(len), Some(slot)) => {
            slot.copy_from_slice(&len.to_le_bytes());
            Ok(())
        }
        (Err(e), ..) | (_, Err(e), _) => {
            list.truncate(start);
            Err(e)
        }
        (.., None) => Err(EncodeError::Overflow),
    }
}

/// PDB: `FragmentPacket::Finalize`, then the frames go to the end of a frame
/// list. On error the list does not change.
pub(crate) fn push_fragment_packet(list: &mut Vec<u8>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let start = list.len();
    let res = fp
        .frames()
        .and_then(|mut frames| frames.try_for_each(|frame| push_plain_frame(list, frame)));
    if res.is_err() {
        list.truncate(start);
    }
    res
}

/// Queues each frame of a frame list for a session.
pub(crate) fn send_frames<M, J>(
    out: &mut Outbox<M, J>,
    session: SessionId,
    list: &[u8],
) -> Result<(), EncodeError> {
    for frame in frames(list) {
        out.send_frame(session, frame)?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
pub(crate) mod tests {
    use proto::lobby_gate::{LobbyGateGetWorldInfoListOk, LobbyGateKickNotify};
    use proto::{FragmentAdd, FragmentPacketConcatenater};

    use super::*;

    /// Joins the chunks of a frame list. It checks the markers with a
    /// concatenater, as the client does.
    pub(crate) fn concat(list: &[u8]) -> (u16, Vec<u8>) {
        let mut c = FragmentPacketConcatenater::new();
        let count = frames(list).count();
        for (i, frame) in frames(list).enumerate() {
            let cmd = u16::from_le_bytes([frame[0], frame[1]]);
            assert!(frame.len() <= proto::fragment::MAX_FRAME);
            match c.add(cmd, &frame[2..]).expect("valid fragment") {
                FragmentAdd::Completed(payload) => {
                    assert_eq!(i, count - 1);
                    return (cmd, payload.to_vec());
                }
                FragmentAdd::More => assert!(i < count - 1),
            }
        }
        panic!("the frame list has no complete packet");
    }

    #[test]
    fn push_frame_and_frames_round_trip() {
        let mut list = Vec::new();
        push_frame(&mut list, &LobbyGateKickNotify { reason: 3 }).unwrap();
        push_frame(&mut list, &LobbyGateKickNotify { reason: 4 }).unwrap();
        let got: Vec<&[u8]> = frames(&list).collect();
        assert_eq!(got, [&[0x0A, 0, 3][..], &[0x0A, 0, 4][..]]);
    }

    #[test]
    fn push_fragment_packet_one_fragment() {
        let mut list = Vec::new();
        let mut fp = FragmentPacket::new(LobbyGateGetWorldInfoListOk::CMD);
        fp.start_repeat().unwrap();
        fp.pop_repeat_count().unwrap();
        push_fragment_packet(&mut list, &mut fp).unwrap();
        assert_eq!(list, [8, 0, 0x19, 0, 2, 0, 0, 0, 0, 0]);
        assert_eq!(concat(&list), (0x19, vec![0, 0]));
    }
}
