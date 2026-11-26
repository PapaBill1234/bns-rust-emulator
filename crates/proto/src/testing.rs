//! Test helpers: the round trip, the fixed byte vector and the format check.

use core::fmt::Debug;

use contract::wire::{Command, Decode, Encode, Reader, WStr, Writer};

use crate::field::Fields;
use crate::fragment::{FragmentAdd, FragmentPacket, FragmentPacketConcatenater, MAX_PLAIN_BODY};

/// A `WStr` from UTF-16LE bytes.
pub(crate) fn w(bytes: &'static [u8]) -> WStr<'static> {
    WStr::from_bytes(bytes).unwrap()
}

/// Walks `bytes` with a C++ format string. This is a second reader, with no
/// code from the packet types. It returns the bytes used.
/// `*` = the rest of the body (a `Rest` field).
pub(crate) fn walk(format: &str, bytes: &[u8]) -> Option<usize> {
    fn len16(bytes: &[u8], pos: usize) -> Option<usize> {
        let n = i16::from_le_bytes([*bytes.get(pos)?, *bytes.get(pos + 1)?]);
        usize::try_from(n).ok()
    }
    fn items(f: &[u8], mut fi: usize, bytes: &[u8], mut pos: usize) -> Option<(usize, usize)> {
        while fi < f.len() {
            match f[fi] {
                b'c' | b'Q' => pos += 1,
                b'h' | b'u' | b'U' | b'E' => pos += 2,
                b'd' | b'i' | b'f' => pos += 4,
                b'q' => pos += 8,
                b'o' => pos += 16,
                b's' => pos += 2 + 2 * len16(bytes, pos)?,
                b'b' | b'K' => pos += 2 + len16(bytes, pos)?,
                b'*' => pos = bytes.len(),
                b'C' => {
                    let count = len16(bytes, pos)?;
                    pos += 2;
                    let mut end = fi + 1;
                    for _ in 0..count {
                        (end, pos) = items(f, fi + 1, bytes, pos)?;
                    }
                    if count == 0 {
                        // Find the matching `;`.
                        let mut depth = 0;
                        loop {
                            match f.get(end)? {
                                b'C' => depth += 1,
                                b';' if depth == 0 => break,
                                b';' => depth -= 1,
                                _ => {}
                            }
                            end += 1;
                        }
                    }
                    fi = end;
                }
                b';' => return Some((fi, pos)),
                _ => return None,
            }
            if pos > bytes.len() {
                return None;
            }
            fi += 1;
        }
        Some((fi, pos))
    }
    items(format.as_bytes(), 0, bytes, 0).map(|(_, pos)| pos)
}

/// Checks one packet against its fixed body bytes (the bytes after the command id).
pub(crate) fn check<'a, P>(name: fn(u16) -> Option<&'static str>, packet: &P, body: &'a [u8])
where
    P: Command + Encode + Decode<'a> + Fields + PartialEq + Debug,
{
    // The command id and the PDB name agree with the id table.
    assert_eq!(name(P::CMD), Some(P::NAME));
    // Encode gives the fixed vector.
    let mut buf = Vec::new();
    packet.encode(&mut Writer::new(&mut buf, MAX_PLAIN_BODY)).unwrap();
    assert_eq!(buf, body, "{}: encode", P::NAME);
    // Decode gives the packet back and uses all bytes.
    let mut r = Reader::new(body);
    assert_eq!(&P::decode(&mut r).unwrap(), packet, "{}: decode", P::NAME);
    assert_eq!(r.remaining(), 0, "{}: decode left bytes", P::NAME);
    // The C++ format string gives the same size.
    let format = P::FORMAT.strip_prefix('h').unwrap();
    assert_eq!(
        walk(format, body),
        Some(body.len()),
        "{}: format {}",
        P::NAME,
        P::FORMAT
    );
    // A cut body is an error, not a panic. (`*` takes any size.)
    if !format.contains('*') {
        for cut in 0..body.len() {
            assert!(
                P::decode(&mut Reader::new(&body[..cut])).is_err(),
                "{}: cut {cut}",
                P::NAME
            );
        }
    }
}

/// Checks one record against its fixed bytes.
pub(crate) fn check_record<'a, R>(record: &R, bytes: &'a [u8])
where
    R: Fields + Decode<'a> + PartialEq + Debug,
{
    let mut buf = Vec::new();
    record.fields(&mut Writer::new(&mut buf, MAX_PLAIN_BODY)).unwrap();
    assert_eq!(buf, bytes, "{}: encode", R::FORMAT);
    let mut r = Reader::new(bytes);
    assert_eq!(&R::decode(&mut r).unwrap(), record, "{}: decode", R::FORMAT);
    assert_eq!(r.remaining(), 0);
    let format = R::FORMAT.strip_prefix("hi").unwrap_or(R::FORMAT);
    assert_eq!(walk(format, bytes), Some(bytes.len()), "format {}", R::FORMAT);
    for cut in 0..bytes.len() {
        assert!(R::decode(&mut Reader::new(&bytes[..cut])).is_err());
    }
}

/// Checks one fragment packet: the single frame that `build` makes, against
/// the fixed frame bytes (`[cmd][marker][payload]`) and the full C++ format.
pub(crate) fn check_fragment(
    name: fn(u16) -> Option<&'static str>,
    cmd: u16,
    pdb: &str,
    format: &str,
    build: impl FnOnce(&mut FragmentPacket),
    frame: &[u8],
) {
    assert_eq!(name(cmd), Some(pdb));
    let mut fp = FragmentPacket::new(cmd);
    build(&mut fp);
    let frames: Vec<Vec<u8>> = fp.frames().unwrap().map(<[u8]>::to_vec).collect();
    assert_eq!(frames, [frame.to_vec()], "{pdb}: frames");
    let mut joiner = FragmentPacketConcatenater::new();
    let payload = match joiner.add(cmd, &frame[2..]).unwrap() {
        FragmentAdd::Completed(payload) => payload,
        FragmentAdd::More => panic!("{pdb}: not complete"),
    };
    assert_eq!(payload, &frame[6..]);
    let format = format.strip_prefix("hi").unwrap();
    assert_eq!(
        walk(format, payload),
        Some(payload.len()),
        "{pdb}: format {format}"
    );
}
