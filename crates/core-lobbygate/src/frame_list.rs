//! Frame lists: the memory form of packets that wait for a send.
//!
// LIFT: no PDB name. The C++ keeps a finished `FragmentPacket` object (world
// list, schedule list, contents rule list) and sends it from each thread. The
// port keeps the frames as plain bytes, so a list can go to another shard in
// a `Msg` and a cached list is one allocation.
//!
//! A frame list is `[len: u16][plain frame]` for each frame. A plain frame is
//! `[cmd: u16][body]`. The fragment frames come from `proto::FragmentPacket`.
//! The read side (`frame_list`, `send_frames`) is in `proto::fragment`.

pub(crate) use proto::fragment::{push_bypass_frame, push_fragment_packet, push_frame};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
pub(crate) mod tests {
    use proto::fragment::frame_list as frames;
    use proto::{FragmentAdd, FragmentPacketConcatenater};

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
}
