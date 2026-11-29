//! `PublisherLibsFunctions.cpp` (lift file `publisherlibsfunctions.cpp`): the C API that the GameDaemon gives to
//! the publisher libraries. A function takes `void *` handles. No lifted code calls the functions
//! ("no live caller yet" in the lift).
//!
//! | C API group | Rust |
//! | --- | --- |
//! | `getPacketCommand`, `freeSize`, `fpFreeSize`, `fpGetPacket`, `incRepeat`, `fpIncRepeat` | Ported here, on the [`crate::packet_util`] frame model. |
//! | `getInternalAddress`, `getPublicAddress` | [`crate::daemon::Daemon::get_internal_address`], [`crate::daemon::Daemon::get_public_address`]. |
//! | `composeV`, `fpCompose`, `fpComposeV`, `startRepeat`, `endRepeat`, `fpStartRepeat`, `fpEndRepeat`, `fpCreatePacket`, `allocate`, `fpAllocate` | `replaced` by `proto::fragment::FragmentPacket` and the typed `Fields` (override file `r4-gd-7.tsv`). The tests below keep the frame sizes of the C++ calls. |
//! | `closeRepeat`, `decRepeat` | `replaced` by `proto::fragment::repeat_count` and a caller loop. |
//! | `copyPacket`, `deletePacket*`, `fpDeletePacket`, `packetBufferAlloc`, `logBufferAlloc` | `replaced`: a Rust `Vec` owns each frame. No packet buffer pool. |

use crate::packet_util::{FragmentPacket, PACKET_BUFFER_SIZE, Packet, PacketPos, RepeatPacketComposer};

/// PDB: `getPacketCommand` (GameDaemon 0x1a4360). The `short` at `CurHeader + 2`: the command of the frame.
// BUG(fixed): a packet with no `CurHeader` reads a null pointer in the C++ (access violation). Fix: the result is
// 0. Client sees: same (no lifted caller).
pub fn get_packet_command(packet: &Packet) -> i32 {
    let Some(frame) = packet.cur_header else {
        return 0;
    };
    packet.short(PacketPos { frame, offset: 2 }).map_or(0, i32::from)
}

/// PDB: `freeSize` (GameDaemon 0x1a4900). The free bytes of the current frame (4000 less its size), or 0 when
/// the packet has no frame. The C++ takes the `unsigned short` of the difference.
pub fn free_size(packet: &Packet) -> i32 {
    packet
        .header_size()
        .map_or(0, |size| i32::from(PACKET_BUFFER_SIZE.wrapping_sub(size)))
}

/// PDB: `fpFreeSize` (GameDaemon 0x1a4fb0). It is `freeSize` of the packet in the fragment packet.
pub fn fp_free_size(fp: &FragmentPacket) -> i32 {
    free_size(&fp.packet)
}

/// PDB: `fpGetPacket` (GameDaemon 0x1a4f50). It gives the packet in the fragment packet. The C++ writes the
/// pointer to `*out` and gives `true`.
pub fn fp_get_packet(fp: &mut FragmentPacket) -> &mut Packet {
    &mut fp.packet
}

/// PDB: `incRepeat` (GameDaemon 0x1a4840). It sets the format index after the start of the top repeat group and
/// adds 1 to its count. This is `Packet::IncRepeatCount`: the C++ ignores the first argument and reads the count
/// through the composer pointer. The port needs the packet because the count is in its frame.
pub fn inc_repeat(packet: &mut Packet, composer: &mut RepeatPacketComposer) -> bool {
    packet.inc_repeat_count(composer);
    true
}

/// PDB: `fpIncRepeat` (GameDaemon 0x1a4d20). It calls `FragmentPacket::IncRepeatCount` (the same steps as
/// [`inc_repeat`]).
pub fn fp_inc_repeat(fp: &mut FragmentPacket) -> bool {
    fp.packet.inc_repeat_count(&mut fp.composer);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_and_free_size() {
        let mut p = Packet::default();
        assert_eq!((get_packet_command(&p), free_size(&p)), (0, 0));
        p.push_frame(8);
        // The command word is at offset 2.
        p.frames[0][2..4].copy_from_slice(&0x1234i16.to_le_bytes());
        assert_eq!((get_packet_command(&p), free_size(&p)), (0x1234, 3992));
        p.frames[0][2..4].copy_from_slice(&(-2i16).to_le_bytes());
        assert_eq!(get_packet_command(&p), -2);
        p.add_size(3990);
        assert_eq!(free_size(&p), 2);
    }

    #[test]
    fn fp_functions_use_the_packet_in_the_fragment_packet() {
        let mut fp = FragmentPacket::default();
        assert_eq!(fp_free_size(&fp), 0);
        fp_get_packet(&mut fp).push_frame(8);
        assert_eq!(fp_free_size(&fp), 3992);
        fp.composer.top = 0;
        fp.composer.start = [4, 0, 0];
        fp.composer.counts = [Some(PacketPos { frame: 0, offset: 8 }), None, None];
        assert!(fp_inc_repeat(&mut fp));
        assert!(fp_inc_repeat(&mut fp));
        assert_eq!(fp.composer.index, 5);
        assert_eq!(fp.packet.short(PacketPos { frame: 0, offset: 8 }), Some(2));
    }

    #[test]
    fn inc_repeat_in_inner_packet() {
        let mut p = Packet::default();
        p.push_frame(10);
        let mut c = RepeatPacketComposer {
            top: 1,
            sub_top: 0,
            start: [0, 7, 0],
            counts: [None, Some(PacketPos { frame: 0, offset: 6 }), None],
            ..RepeatPacketComposer::default()
        };
        assert!(inc_repeat(&mut p, &mut c));
        assert_eq!((c.sub[0].index, c.index), (8, 0));
        assert_eq!(p.short(PacketPos { frame: 0, offset: 6 }), Some(1));
    }

    /// The `fpCreatePacket` call (`FragmentPacket` constructor, then `Packet::Allocate`) gives one frame of
    /// 8 bytes (the 2-byte size, the command and the 4-byte marker). The Rust `proto` fragment packet has the
    /// same free size. The `fpStartRepeat`, `fpEndRepeat`, `fpIncRepeat` and `fpCompose` calls map to
    /// `start_repeat`, `pop_repeat_count`, `inc_repeat_count` and `compose` (see the tests of `proto::fragment`).
    #[test]
    fn fp_create_packet_is_proto_new_and_allocate() {
        let mut fp = proto::fragment::FragmentPacket::new(0x0123);
        fp.allocate();
        assert_eq!(fp.frame_count(), 1);
        let mut model = FragmentPacket::default();
        model.packet.push_frame(8);
        assert_eq!(
            i32::try_from(fp.free_size()).ok(),
            Some(fp_free_size(&model)),
            "the free size after fpCreatePacket"
        );
        // `fpStartRepeat`: the count of the open group is 0, then `fpIncRepeat` adds 1.
        assert!(fp.start_repeat().is_ok());
        assert!(fp.inc_repeat_count().is_ok());
        assert!(fp.pop_repeat_count().is_ok());
        assert_eq!(fp.free_size(), 3990);
        let frames: Vec<Vec<u8>> = fp
            .frames()
            .map(|it| it.map(<[u8]>::to_vec).collect::<Vec<_>>())
            .unwrap_or_default();
        assert_eq!(frames, vec![vec![0x23, 0x01, 2, 0, 0, 0, 1, 0]]);
    }
}
