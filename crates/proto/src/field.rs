//! One wire field of a packet: the Rust side of one C++ format character.
//!
//! | C++ format | Rust field type |
//! | --- | --- |
//! | `c`, `Q` | `u8` (`i8` when the C++ value is signed) |
//! | `h`, `u`, `U` | `i16` (`u16` when the C++ value is unsigned) |
//! | `E` | the fail-reason newtype of the module |
//! | `d`, `i` | `i32` (`u32` when the C++ value is unsigned) |
//! | `q` | `i64` (`u64` when the C++ value is unsigned) |
//! | `o` | `[u8; 16]` (C++ `id128`) |
//! | `s` | [`WStr`] |
//! | `b`, `K` | `&[u8]` |
//! | raw bytes to the end of the body | [`Rest`] |
//! | `C` ... `;` | not a field: see [`crate::fragment`] |

use contract::wire::{Decode, DecodeError, DecodeErrorKind, EncodeError, Reader, WStr, Writer};

/// One wire field. The field type selects the wire form.
// LIFT: no PDB name. It replaces one `case` of `PacketBuffer::Compose` and `PacketBuffer::Decompose`.
pub trait Field<'a>: Sized {
    /// Writes the field.
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError>;

    /// Reads the field as a view.
    fn get(r: &mut Reader<'a>) -> Result<Self, DecodeError>;

    /// Reads the field with the size limit of the C++ receive buffer.
    /// A type with no length ignores the limit.
    #[inline]
    fn get_max(r: &mut Reader<'a>, max: usize) -> Result<Self, DecodeError> {
        let _ = max;
        Self::get(r)
    }
}

macro_rules! int_field {
    ($($t:ident),*) => {$(
        impl<'a> Field<'a> for $t {
            #[inline]
            fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                w.$t(*self).map(|_| ())
            }
            #[inline]
            fn get(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
                r.$t()
            }
        }
    )*};
}
int_field!(u8, i8, u16, i16, u32, i32, u64, i64);

/// Format `o`: 16 raw bytes. PDB: `id128`.
impl<'a> Field<'a> for [u8; 16] {
    #[inline]
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.bytes16(self).map(|_| ())
    }
    #[inline]
    fn get(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        r.bytes16()
    }
}

/// Format `s`. The limit is in UTF-16 code units, without the C++ terminator.
impl<'a> Field<'a> for WStr<'a> {
    #[inline]
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.wstr(*self).map(|_| ())
    }
    #[inline]
    fn get(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        r.wstr()
    }
    #[inline]
    fn get_max(r: &mut Reader<'a>, max: usize) -> Result<Self, DecodeError> {
        r.wstr_max(max)
    }
}

/// Format `b` and `K`. The limit is in bytes.
impl<'a> Field<'a> for &'a [u8] {
    #[inline]
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.blob(self).map(|_| ())
    }
    #[inline]
    fn get(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        r.blob()
    }
    #[inline]
    fn get_max(r: &mut Reader<'a>, max: usize) -> Result<Self, DecodeError> {
        r.blob_max(max)
    }
}

/// All bytes to the end of the body, with no length prefix.
///
/// The C++ code relays the tail of a packet with `Packet::Add` and
/// `PacketBuffer::Add`. There is no format character for it.
// LIFT: no PDB name. See `HandleLobbyGate_BypassPacket` (LobbyGate) and `RelayHeader` (CacheGate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rest<'a>(pub &'a [u8]);

impl<'a> Field<'a> for Rest<'a> {
    #[inline]
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.put(self.0).map(|_| ())
    }
    #[inline]
    fn get(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        let n = r.remaining();
        r.take(n).map(Rest)
    }
    #[inline]
    fn get_max(r: &mut Reader<'a>, max: usize) -> Result<Self, DecodeError> {
        if r.remaining() > max {
            return Err(r.error(DecodeErrorKind::BadLength));
        }
        Self::get(r)
    }
}

/// A target for the fields of a record, one field at a time.
///
/// A [`Writer`] is a sink for a plain packet. A
/// [`FragmentPacket`](crate::fragment::FragmentPacket) is a sink that can
/// start a new frame between two fields.
// LIFT: no PDB name. The C++ code gives one format character at a time to `Packet::ComposeV` (LobbyGate 0x16A50).
pub trait FieldSink {
    /// Writes one field.
    fn field<'f, F: Field<'f>>(&mut self, field: &F) -> Result<(), EncodeError>;

    /// Makes sure that `need` bytes are free in the current frame (`[reserve N]`
    /// in `record!`). A sink with one frame does nothing.
    #[inline]
    fn reserve(&mut self, need: usize) {
        let _ = need;
    }
}

impl FieldSink for Writer<'_> {
    #[inline]
    fn field<'f, F: Field<'f>>(&mut self, field: &F) -> Result<(), EncodeError> {
        field.put(self)
    }
}

/// A record that can give its fields to a [`FieldSink`] in wire order.
/// The `packet!` and `record!` macros write this impl.
// LIFT: no PDB name. One record is one `Compose(n, ...)` call at a C++ call site.
pub trait Fields {
    /// The C++ format characters of the record. A packet has the command `h`
    /// first. A fragment head has `hi` first (command, size marker).
    const FORMAT: &'static str;

    /// Gives each field to the sink, in wire order.
    fn fields<S: FieldSink>(&self, sink: &mut S) -> Result<(), EncodeError>;
}

/// A repeat block of a plain packet: format `C` ... `;`. A `u16` count, then the items.
///
/// The send side gives a slice of items (`Items`). The decode side gets a view
/// of the wire bytes (`Wire`) and reads the items with [`Repeat::iter`]. Decode
/// does not allocate. Two values are equal when their items are equal.
///
/// Do not use it in a fragment packet. There, the count and each item go
/// through `FragmentPacket`, because a new frame can start between two items.
// LIFT: no PDB name. PDB: `RepeatPacketComposer::PushRepeatCount`, `IncRepeatCount`, `PopRepeatCount`.
#[derive(Clone, Copy, Debug)]
pub enum Repeat<'a, T> {
    /// Items in memory, for encode.
    Items(&'a [T]),
    /// Items on the wire, from decode. Each item is already checked.
    Wire {
        /// The number of items.
        count: u16,
        /// The encoded items, back to back.
        bytes: &'a [u8],
    },
}

impl<'a, T: Decode<'a> + Copy> Repeat<'a, T> {
    /// The number of items.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Items(items) => items.len(),
            Self::Wire { count, .. } => usize::from(*count),
        }
    }

    /// True when there is no item.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads the items in order.
    #[must_use]
    pub fn iter(&self) -> RepeatIter<'a, T> {
        match *self {
            Self::Items(items) => RepeatIter::Items(items.iter()),
            Self::Wire { count, bytes } => RepeatIter::Wire {
                left: count,
                r: Reader::new(bytes),
            },
        }
    }
}

/// The iterator of [`Repeat::iter`].
#[derive(Clone, Debug)]
pub enum RepeatIter<'a, T> {
    /// Over items in memory.
    Items(core::slice::Iter<'a, T>),
    /// Over items on the wire.
    Wire {
        /// The number of items left.
        left: u16,
        /// The reader at the next item.
        r: Reader<'a>,
    },
}

impl<'a, T: Decode<'a> + Copy> Iterator for RepeatIter<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        match self {
            Self::Items(it) => it.next().copied(),
            Self::Wire { left, r } => {
                *left = left.checked_sub(1)?;
                T::decode(r).ok()
            }
        }
    }
}

impl<'a, T: Decode<'a> + Copy + PartialEq> PartialEq for Repeat<'a, T> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl<'a, T: Decode<'a> + Copy + Eq> Eq for Repeat<'a, T> {}

impl<'a, T: Fields + Decode<'a> + Copy> Field<'a> for Repeat<'a, T> {
    fn put(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        match *self {
            Self::Items(items) => {
                let count = u16::try_from(items.len()).map_err(|_| EncodeError::TooLong)?;
                w.u16(count)?;
                for item in items {
                    item.fields(w)?;
                }
            }
            Self::Wire { count, bytes } => {
                w.u16(count)?;
                w.put(bytes)?;
            }
        }
        Ok(())
    }

    fn get(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        let count = r.u16()?;
        let mut start = r.clone();
        for _ in 0..count {
            T::decode(r)?;
        }
        let bytes = start.take(r.pos() - start.pos())?;
        Ok(Self::Wire { count, bytes })
    }
}
