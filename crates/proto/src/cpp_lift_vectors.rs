//! Differential vectors: the C++ lift code and this crate give the same bytes and the same results.
//!
//! Source: `testdata/cpp_lift_packet.txt`. The C++ lift objects of bns-lift 69967df
//! (`Packet.cpp`, `PacketBuffer.cpp`, `PacketUtil.cpp`, `FragmentPacket.cpp`) wrote it. The build
//! used clang with the mingw target. The run used wine. The tests below give the same inputs to
//! the Rust code.
//!
//! | Tag | C++ code | Rust code |
//! | --- | --- | --- |
//! | `A` | `Packet::Compose` (`PacketBuffer::CheckCompose`, `PacketBuffer::Compose`), `Packet::Add` | [`Field::put`], [`Rest`] |
//! | `A2` | `RepeatPacketComposer` on a plain packet | [`Repeat`] |
//! | `B` | `PacketBuffer::Decompose` with `s` and `b` | [`Reader::wstr_max`], [`Reader::blob_max`] |
//! | `C` | `FragmentPacket`, `FragmentPacketSplitter`, `Packet::ComposeV` | [`FragmentPacket`] |
//! | `D`, `E`, `F`, `G`, `H` | `FragmentPacketConcatenater::Add`, `PacketConcatenateBuffer::Add` | [`FragmentPacketConcatenater`] |
//!
//! The C++ frame has the size header (`[size: u16][cmd][...]`). The Rust frame does not. The
//! Rust send path adds the header (`TrustedPacketCrypt::encrypt`, crate `crypto`).

use contract::wire::{Reader, WStr, Writer};

use crate::field::{Field, FieldSink, Repeat, Rest};
use crate::fragment::{FragmentAdd, FragmentPacket, FragmentPacketConcatenater, MAX_PLAIN_BODY};
use crate::testing::walk;

const DATA: &str = include_str!("../testdata/cpp_lift_packet.txt");

/// The value of one tag in the data file.
fn value(tag: &str) -> &'static str {
    DATA.lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|l| l.strip_prefix(tag)?.strip_prefix(' '))
        .unwrap_or_else(|| panic!("no tag {tag}"))
}

fn hex(tag: &str) -> Vec<u8> {
    let s = value(tag);
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn nums(tag: &str) -> Vec<i64> {
    value(tag).split(' ').map(|n| n.parse().unwrap()).collect()
}

/// Checks the C++ size header and gives the frame after it.
fn strip_size(frame: &[u8]) -> &[u8] {
    let size = usize::from(u16::from_le_bytes([frame[0], frame[1]]));
    assert_eq!(size, frame.len(), "the size header counts itself");
    &frame[2..]
}

fn utf16(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|u| u.to_le_bytes()).collect()
}

/// `A`: format `"hcQhuUEdiqosbK"`, then `Packet::Add` of 2 bytes and of 0 bytes.
#[test]
fn plain_packet_all_fields() {
    let cpp = hex("A");
    let frame = strip_size(&cpp);
    assert_eq!(&frame[..2], &0x1234u16.to_le_bytes());
    let text = utf16(&[u16::from(b'A'), u16::from(b'b'), 0x00e9]);
    let mut body = Vec::new();
    let mut w = Writer::new(&mut body, MAX_PLAIN_BODY);
    w.field(&-2i8).unwrap();
    w.field(&0x7fu8).unwrap();
    w.field(&-3i16).unwrap();
    w.field(&0xfffeu16).unwrap();
    w.field(&0x8001u16).unwrap();
    w.field(&7i16).unwrap();
    w.field(&-5i32).unwrap();
    w.field(&i32::MAX).unwrap();
    w.field(&0x1122_3344_5566_7788i64).unwrap();
    w.field(&core::array::from_fn::<u8, 16, _>(|i| u8::try_from(i).unwrap()))
        .unwrap();
    w.field(&WStr::from_bytes(&text).unwrap()).unwrap();
    w.field(&&[1u8, 2, 3][..]).unwrap();
    w.field(&&[][..]).unwrap();
    w.field(&Rest(&[9, 8])).unwrap();
    w.field(&Rest(&[])).unwrap();
    assert_eq!(body, &frame[2..]);
    assert_eq!(walk("cQhuUEdiqosbK*", &body), Some(body.len()));
}

record! {
    /// One item of the `A2` repeat.
    pub struct A2Item: "d" {
        /// The value.
        pub v: i32,
    }
}

/// `A2`: format `"hCd;q"` with 2 items.
#[test]
fn plain_packet_repeat() {
    let cpp = hex("A2");
    let frame = strip_size(&cpp);
    assert_eq!(&frame[..2], &0x55u16.to_le_bytes());
    let items = [A2Item { v: 100 }, A2Item { v: 101 }];
    let mut body = Vec::new();
    let mut w = Writer::new(&mut body, MAX_PLAIN_BODY);
    w.field(&Repeat::Items(&items)).unwrap();
    w.field(&9i64).unwrap();
    assert_eq!(body, &frame[2..]);
    let mut r = Reader::new(&body);
    let back = Repeat::<A2Item>::get(&mut r).unwrap();
    assert_eq!(back, Repeat::Items(&items));
    assert_eq!(r.i64().unwrap(), 9);
    // C++: the format index after `q` is 5, the end of `"hCd;q"`.
    assert_eq!(nums("A2.index"), [5]);
}

/// `B`: `PacketBuffer::Decompose` gives the bytes used, or 0 for an error.
/// The C++ `s` limit counts the terminator; `wstr_max` does not.
#[test]
fn decompose_limits() {
    struct Case {
        string: bool,
        bytes: &'static [u8],
        dest: usize,
    }
    let cases = [
        Case {
            string: true,
            bytes: &[2, 0, b'a', 0, b'b', 0],
            dest: 3,
        },
        Case {
            string: true,
            bytes: &[2, 0, b'a', 0, b'b', 0],
            dest: 2,
        },
        Case {
            string: true,
            bytes: &[0xff, 0xff],
            dest: 10,
        },
        Case {
            string: true,
            bytes: &[3, 0, b'a', 0, b'b', 0],
            dest: 10,
        },
        Case {
            string: true,
            bytes: &[0, 0],
            dest: 1,
        },
        Case {
            string: true,
            bytes: &[1],
            dest: 1,
        },
        Case {
            string: false,
            bytes: &[2, 0, 7, 8],
            dest: 2,
        },
        Case {
            string: false,
            bytes: &[2, 0, 7, 8],
            dest: 1,
        },
        Case {
            string: false,
            bytes: &[0xfe, 0xff],
            dest: 10,
        },
        Case {
            string: false,
            bytes: &[3, 0, 7, 8],
            dest: 10,
        },
    ];
    for (i, k) in cases.iter().enumerate() {
        let mut r = Reader::new(k.bytes);
        let ok = if k.string {
            r.wstr_max(k.dest - 1).is_ok()
        } else {
            r.blob_max(k.dest).is_ok()
        };
        let used = if ok { i64::try_from(r.pos()).unwrap() } else { 0 };
        assert_eq!([used], nums(&format!("B.{i}"))[..], "case B.{i}");
    }
}

/// The `C` packet: command 0x0abc, format `"hiqCqsCh;;d"`, 120 items.
fn build_c() -> FragmentPacket {
    let mut fp = FragmentPacket::new(0x0abc);
    fp.field(&0x0102_0304_0506_0708i64).unwrap();
    fp.start_repeat().unwrap();
    for i in 0..120u16 {
        let len = (i * 37) % 50;
        let name: Vec<u16> = (0..len).map(|j| u16::from(b'A') + (i + j) % 26).collect();
        let name = utf16(&name);
        fp.field(&(i64::from(i) * 1_000_003)).unwrap();
        fp.field(&WStr::from_bytes(&name).unwrap()).unwrap();
        fp.start_repeat().unwrap();
        for j in 0..i % 4 {
            fp.field(&i16::try_from(i * 10 + j).unwrap()).unwrap();
            fp.inc_repeat_count().unwrap();
        }
        fp.pop_repeat_count().unwrap();
        fp.inc_repeat_count().unwrap();
    }
    fp.pop_repeat_count().unwrap();
    fp.field(&0x77i32).unwrap();
    fp
}

/// The C++ frames of the `C` packet, with the size header.
fn cpp_c_frames() -> Vec<Vec<u8>> {
    (0..)
        .map_while(|i| {
            let tag = format!("C.{i}");
            DATA.lines()
                .any(|l| l.starts_with(&format!("{tag} ")))
                .then(|| hex(&tag))
        })
        .collect()
}

/// `C`: the frame split, the repeat counts and the size markers are equal.
#[test]
fn fragment_packet_frames() {
    let cpp = cpp_c_frames();
    assert!(cpp.len() >= 2, "the vector must have two or more frames");
    let mut fp = build_c();
    let rust: Vec<Vec<u8>> = fp.frames().unwrap().map(<[u8]>::to_vec).collect();
    assert_eq!(rust.len(), cpp.len());
    for (i, (r, c)) in rust.iter().zip(&cpp).enumerate() {
        assert_eq!(r.as_slice(), strip_size(c), "frame C.{i}");
    }
}

/// `D`: the C++ joiner says "more" for each frame and "completed" for the last.
/// The joined payload is the frame payloads in order.
#[test]
fn fragment_concatenater_join() {
    let cpp = cpp_c_frames();
    let mut joiner = FragmentPacketConcatenater::new();
    let mut expected = Vec::new();
    for (i, c) in cpp.iter().enumerate() {
        let frame = strip_size(c);
        expected.extend_from_slice(&frame[6..]);
        let cmd = u16::from_le_bytes([frame[0], frame[1]]);
        let got = joiner.add(cmd, &frame[2..]).unwrap();
        let completed = matches!(got, FragmentAdd::Completed(_));
        assert_eq!(nums(&format!("D.{i}")), [1, i64::from(completed)], "frame D.{i}");
        if let FragmentAdd::Completed(payload) = got {
            assert_eq!(payload, expected.as_slice());
            assert_eq!(nums("D.payload"), [i64::try_from(payload.len()).unwrap(), 1]);
            assert_eq!(walk("qCqsCh;;d", payload), Some(payload.len()));
        }
    }
}

/// `E`: one frame; `F`: a middle frame first; `G`: an end frame with another command;
/// `H`: an end frame with too few bytes.
#[test]
fn fragment_concatenater_cases() {
    // E.
    let cpp = hex("E.0");
    let frame = strip_size(&cpp);
    let mut fp = FragmentPacket::new(0x0101);
    fp.field(&5i32).unwrap();
    assert_eq!(fp.frames().unwrap().collect::<Vec<_>>(), [frame]);
    let mut joiner = FragmentPacketConcatenater::new();
    let FragmentAdd::Completed(payload) = joiner.add(0x0101, &frame[2..]).unwrap() else {
        panic!("E: not complete");
    };
    assert_eq!(nums("E.add"), [1, 1, i64::try_from(payload.len()).unwrap()]);

    // F.
    let mut f = FragmentPacketConcatenater::new();
    assert_eq!(nums("F.mid"), [0, 0]);
    assert!(f.add(0x0101, &[0xff, 0xff, 0xff, 0xff, 1, 2, 3, 4]).is_err());

    // G.
    let first = [8, 0, 0, 0, 1, 2, 3, 4];
    let mut g = FragmentPacketConcatenater::new();
    assert_eq!(nums("G.first"), [1, 0]);
    assert_eq!(g.add(0x0101, &first).unwrap(), FragmentAdd::More);
    assert_eq!(nums("G.last"), [0, 0]);
    assert!(g.add(0x0102, &[0, 0, 0, 0, 5, 6, 7, 8]).is_err());

    // H.
    let mut h = FragmentPacketConcatenater::new();
    assert_eq!(h.add(0x0101, &first).unwrap(), FragmentAdd::More);
    assert_eq!(nums("H.last"), [0, 0]);
    assert!(h.add(0x0101, &[0, 0, 0, 0, 5, 6]).is_err());
}
