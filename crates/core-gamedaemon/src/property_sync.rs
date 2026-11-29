//! `PropertySync.cpp` (lift file `propertysync.cpp`): the sync buffer of a property. A sync buffer keeps the
//! changed fields of one sync group in a byte buffer, and the DB sync count of each field.
//!
//! LIFT: the views below have only the members that the sync buffer code reads. `property::FieldDef` and
//! `property::SyncBufferDef` are still empty stand-ins for the static define tables.
//!
//! PARITY: a failed assert logs "== CRASH == ASSERT CRASH" and the C++ stops the daemon (`MakeCrash`). The port logs
//! the line and gives `false` (or `-1`, or no change). A C++ null `define` read is a crash; the port gives the same
//! failed result with no log line.

/// LIFT: the C++ `short` of a 32-bit value (the low 16 bits).
fn low_i16(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// LIFT: the 15-bit `Field::index` of a value (the low 15 bits).
fn index15(value: i32) -> u16 {
    let b = value.to_le_bytes();
    u16::from_le_bytes([b[0], b[1]]) & 0x7FFF
}

/// LIFT: the crash line of the inlined assert macro (`source\PropertySync.cpp`, `line`).
fn assert_crash(line: u32) {
    tracing::error!(
        file = "source\\PropertySync.cpp",
        line,
        "== CRASH == ASSERT CRASH"
    );
}

/// PDB: `Field` (2 bytes): `valid : 1` and `index : 15`. The place of one field in the sync buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncField {
    /// PDB: `Field::valid`. The field is in the buffer.
    pub valid: bool,
    /// PDB: `Field::index`. The byte offset of the field in the buffer (15 bits).
    pub index: u16,
}

/// PDB: `SyncBuffer::Def` (0x18). The static define of one sync group.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncDef {
    /// PDB: `SyncBuffer::Def::type` (+0). 1 = no field header, 2 = a bit field header for type 10, 3 = one slot
    /// for each field.
    pub r#type: u8,
    /// PDB: `SyncBuffer::Def::db` (+1). The group has DB sync counts.
    pub db: bool,
    /// PDB: `SyncBuffer::Def::dynamic` (+2). `Clear` can empty the group.
    pub dynamic: bool,
    /// PDB: `SyncBuffer::Def::initUpdate` (+3). An init `Set` writes the field.
    pub init_update: bool,
    /// PDB: `SyncBuffer::Def::initSize` (+4).
    pub init_size: i16,
    /// PDB: `SyncBuffer::Def::initCount` (+6).
    pub init_count: i16,
    /// PDB: `SyncBuffer::Def::maxSize` (+8). The buffer size in bytes.
    pub max_size: i16,
    /// PDB: `SyncBuffer::Def::fcount` (+12).
    pub fcount: i32,
    /// PDB: `SyncBuffer::Def::field` (+16). The first field places.
    pub field: Vec<SyncField>,
}

/// PDB: `DbField` (0x28). The DB state of one field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DbField {
    /// PDB: `DbField::syncCount` (+0). -1 = no `Set` yet.
    pub sync_count: i16,
    /// PDB: `DbField::paramSize` (+8).
    pub param_size: u64,
    /// PDB: `DbField::result` (+16).
    pub result: u64,
    /// PDB: `DbField::buffer` (+24 size, +32 pointer). `None` is the null pointer.
    pub buffer: Option<Vec<u8>>,
}

/// PDB: `Field::Def` (0xB8). Only the members that `SyncBuffer::Set` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldDefView {
    /// PDB: `Field::Def::id` (+2).
    pub id: u16,
    /// PDB: `Field::Def::type` (+4). 10 = a bit field.
    pub r#type: u8,
    /// PDB: `Field::Def::bitfield.start` (+0xA0).
    pub bit_start: u16,
    /// PDB: `Field::Def::db.priority` (+0xB2). The sync count that starts a DB update. 0 or less = no update.
    pub priority: i16,
}

/// LIFT: the arguments of the not lifted `SyncBuffer::set` (0x688560) that `SyncBuffer::Set` gives to its stand-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetCall<'d> {
    /// The field index.
    pub findex: i32,
    /// The byte offset of the field body in the buffer.
    pub body: usize,
    /// The field data.
    pub data: &'d [u8],
    /// The C++ `size`.
    pub size: i32,
    /// `true` when the field is in the buffer already.
    pub overwrite: bool,
}

/// PDB: `SyncBuffer` (0x28). `'a` is the life of the static define.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncBuffer<'a> {
    /// PDB: `SyncBuffer::define` (+0). `None` is the null pointer.
    pub define: Option<&'a SyncDef>,
    /// PDB: `SyncBuffer::curCount` (+8). The count of fields in the buffer.
    pub cur_count: i16,
    /// PDB: `SyncBuffer::curSize` (+10). The used bytes of the buffer.
    pub cur_size: i16,
    /// PDB: `SyncBuffer::buffer` (+16). `maxSize` bytes.
    pub buffer: Vec<u8>,
    /// PDB: `SyncBuffer::field` (+24). `fcount` places.
    pub field: Vec<SyncField>,
    /// PDB: `SyncBuffer::dbField` (+32). `None` is the null pointer (a group with no DB).
    pub db_field: Option<Vec<DbField>>,
}

impl<'a> SyncBuffer<'a> {
    /// LIFT: the field count of the define as an index bound.
    fn fcount(&self) -> usize {
        self.define.map_or(0, |d| usize::try_from(d.fcount).unwrap_or(0))
    }

    /// PDB: `SyncBuffer::Initialize` (GameDaemon 0x687df0, the `SyncBuffer::Def const *` overload). It makes an
    /// empty buffer of `maxSize` bytes and copies the first field places of the define.
    pub fn initialize(&mut self, def: Option<&'a SyncDef>) -> bool {
        // LIFT: a field table shorter than `fcount` is a bad define too (the C++ reads past the table).
        let Some(d) = def.filter(|d| {
            d.max_size > 0
                && (1..=3).contains(&d.r#type)
                && d.fcount > 0
                && usize::try_from(d.fcount).is_ok_and(|n| n <= d.field.len())
        }) else {
            assert_crash(86);
            return false;
        };
        let fcount = usize::try_from(d.fcount).unwrap_or(0);
        self.define = Some(d);
        self.cur_count = d.init_count;
        self.cur_size = d.init_size;
        self.buffer = vec![0; usize::try_from(d.max_size).unwrap_or(0)];
        self.field = d.field[..fcount].to_vec();
        if d.db {
            let empty = DbField {
                sync_count: -1,
                ..DbField::default()
            };
            self.db_field = Some(vec![empty; fcount]);
        }
        true
    }

    /// PDB: `SyncBuffer::Initialize` (GameDaemon 0x687fc0, the `SyncBuffer const *` overload). It copies the define,
    /// the counts, the used bytes, the field places and the DB fields of `sbuf`.
    pub fn initialize_from(&mut self, sbuf: &SyncBuffer<'a>) -> bool {
        let Some(define) = sbuf.define else {
            return false;
        };
        let fcount = usize::try_from(define.fcount).unwrap_or(0);
        self.define = Some(define);
        self.cur_count = sbuf.cur_count;
        self.cur_size = sbuf.cur_size;
        // LIFT: the C++ `Alloc` does not clear the bytes after `curSize`. The port gives 0 bytes.
        self.buffer = vec![0; usize::try_from(define.max_size).unwrap_or(0)];
        let used = usize::try_from(sbuf.cur_size)
            .unwrap_or(0)
            .min(self.buffer.len())
            .min(sbuf.buffer.len());
        self.buffer[..used].copy_from_slice(&sbuf.buffer[..used]);
        self.field = sbuf.field.iter().copied().take(fcount).collect();
        if define.db {
            // BUG(fixed): the C++ copies the `DbField::buffer` pointers. Then two buffers free one block in
            // `~SyncBuffer`. Fix: the port copies the block. Client sees: same.
            self.db_field = sbuf
                .db_field
                .as_ref()
                .map(|f| f.iter().take(fcount).cloned().collect());
        }
        true
    }

    /// PDB: `SyncBuffer::Clear` (GameDaemon 0x6880c0). It empties a dynamic group and sets the DB sync counts to 0.
    /// A group that is not dynamic gives `false`.
    pub fn clear(&mut self) -> bool {
        if !self.define.is_some_and(|d| d.dynamic) {
            return false;
        }
        self.cur_count = 0;
        self.cur_size = 0;
        let fcount = self.fcount();
        for f in self.field.iter_mut().take(fcount) {
            *f = SyncField::default();
        }
        if let Some(db) = self.db_field.as_mut() {
            for f in db.iter_mut().take(fcount) {
                f.sync_count = 0;
            }
        }
        true
    }

    /// PDB: `SyncBuffer::Copy` (GameDaemon 0x688130). It copies the used bytes to `buffer` and gives their count.
    /// With `clear`, it then calls [`Self::clear`]. A null or small buffer gives -1.
    // LIFT: the C++ does not use `count`.
    pub fn copy(
        &mut self,
        buffer: Option<&mut [u8]>,
        size: u64,
        _count: Option<&mut i16>,
        clear: bool,
    ) -> i16 {
        let cur_size = self.cur_size;
        // LIFT: the C++ compares `size` with the sign-extended `curSize`. A negative `curSize` gives -1.
        let Some(buffer) = buffer.filter(|_| size >= i64::from(cur_size).cast_unsigned()) else {
            return -1;
        };
        let n = usize::try_from(cur_size).unwrap_or(0);
        // LIFT: `size` is the C++ buffer size. A slice shorter than the used bytes gives -1.
        let (Some(dst), Some(src)) = (buffer.get_mut(..n), self.buffer.get(..n)) else {
            return -1;
        };
        dst.copy_from_slice(src);
        if clear {
            self.clear();
        }
        cur_size
    }

    /// LIFT: it writes `bytes` at `pos`. A write past the buffer gives `false` (the C++ writes past the heap block).
    fn put(&mut self, pos: usize, bytes: &[u8]) -> bool {
        match self.buffer.get_mut(pos..pos + bytes.len()) {
            Some(dst) => {
                dst.copy_from_slice(bytes);
                true
            }
            None => false,
        }
    }

    /// PDB: `SyncBuffer::Set` (GameDaemon 0x6881b0). It writes field `findex` to the buffer. A new field goes at the
    /// end of the used bytes (with its 2-byte header when `type` is not 1). `update` tells if the DB sync count
    /// reached the field priority.
    ///
    /// LIFT: `set` is the stand-in for the not lifted `SyncBuffer::set` (0x688560). It gets the buffer, the field
    /// define, the call and `oldSize`, and gives the offset after the field body.
    #[expect(
        clippy::too_many_arguments,
        reason = "PDB signature plus the stand-in for SyncBuffer::set"
    )]
    pub fn set(
        &mut self,
        fdef: Option<&FieldDefView>,
        findex: i32,
        data: Option<&[u8]>,
        size: i32,
        init: bool,
        update: Option<&mut bool>,
        didx_start: i32,
        didx_end: i32,
        set: impl FnOnce(&mut Self, &FieldDefView, SetCall<'_>, &mut i16) -> usize,
    ) -> bool {
        let Some(define) = self.define else {
            return false;
        };
        let fcount = self.fcount();
        let slot = usize::try_from(findex).ok().filter(|&i| i < fcount);
        let (Some(fd), Some(slot)) = (fdef, slot) else {
            assert_crash(170);
            return false;
        };
        let Some(data) = data.filter(|_| size >= 0) else {
            assert_crash(171);
            return false;
        };
        if init && !define.init_update {
            return true;
        }
        let Some(&f) = self.field.get(slot) else {
            return false;
        };
        let cur = usize::try_from(self.cur_size).unwrap_or(0);
        let mut is_new = false;
        let mut old_size: i16 = 0;
        let pos = if f.valid {
            usize::from(f.index)
        } else {
            let place = SyncField {
                valid: true,
                index: index15(i32::from(self.cur_size)),
            };
            if define.r#type == 3 || didx_start < 0 {
                self.field[slot] = place;
            } else {
                // LIFT: the C++ does not check the range. The port skips the places past the table.
                for i in didx_start..=didx_end {
                    if let Some(p) = usize::try_from(i).ok().and_then(|i| self.field.get_mut(i)) {
                        *p = place;
                    }
                }
            }
            is_new = true;
            self.cur_count = self.cur_count.wrapping_add(1);
            cur
        };
        let mut body = pos;
        if define.r#type != 1 {
            let head = if define.r#type == 2 && fd.r#type == 10 {
                fd.bit_start
            } else {
                fd.id
            };
            if !self.put(pos, &head.to_le_bytes()) {
                assert_crash(229);
                return false;
            }
            body = pos + 2;
        }
        let call = SetCall {
            findex,
            body,
            data,
            size,
            overwrite: !is_new,
        };
        let end = set(self, fd, call, &mut old_size);
        if is_new || old_size > 0 {
            if old_size > 0 && define.r#type != 1 {
                old_size = old_size.wrapping_add(2);
            }
            let grow = i32::try_from(end.wrapping_sub(pos).cast_signed()).unwrap_or(0);
            self.cur_size = self.cur_size.wrapping_add(low_i16(grow)).wrapping_sub(old_size);
            if self.cur_size > define.max_size {
                assert_crash(229);
                return false;
            }
        }
        let db_count = self.db_field.as_mut().and_then(|db| db.get_mut(slot)).map(|db| {
            if db.sync_count < 0 {
                db.sync_count = 0;
            }
            if !init && fd.priority > 0 {
                db.sync_count = db.sync_count.wrapping_add(1);
            }
            db.sync_count
        });
        if let Some(update) = update {
            *update = db_count.is_some_and(|count| fd.priority > 0 && fd.priority <= count);
        }
        true
    }

    /// PDB: `SyncBuffer::setString` (GameDaemon 0x6888d0). It writes a string field at `buf`: the unit count (2
    /// bytes), then the units. With `overwrite`, it moves the bytes after the old string and gives the old size in
    /// `old_size`. A negative `len` uses the length of `data` up to its first 0. It gives the offset after the units.
    pub fn set_string(
        &mut self,
        buf: usize,
        data: &[u16],
        len: i16,
        fidx: i32,
        overwrite: bool,
        old_size: &mut i16,
    ) -> usize {
        let len = if len < 0 {
            low_i16(i32::try_from(crate::wide::wcslen(data)).unwrap_or(i32::MAX))
        } else {
            len
        };
        if overwrite {
            let cur = self
                .buffer
                .get(buf..buf + 2)
                .map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
            let diff = len.wrapping_sub(cur);
            let old_bytes = low_i16(2 * (i32::from(cur) + 1));
            *old_size = old_bytes;
            let at = buf.wrapping_add_signed(isize::from(old_bytes));
            self.realign(fidx, at, low_i16(2 * i32::from(diff)));
        }
        self.put(buf, &len.to_le_bytes());
        let units = usize::try_from(len).unwrap_or(0);
        // LIFT: the C++ copies `len` units and can read past `data`. The port copies only the units of `data`.
        let bytes: Vec<u8> = data.iter().take(units).flat_map(|u| u.to_le_bytes()).collect();
        self.put(buf + 2, &bytes);
        buf + 2 * units + 2
    }

    /// PDB: `SyncBuffer::realign` (GameDaemon 0x688990). It moves the used bytes from `pos` by `resize` bytes, and
    /// moves the place of each other field at or after `pos` by the same count.
    pub fn realign(&mut self, findex: i32, pos: usize, resize: i16) {
        let from = low_i16(i32::try_from(pos).unwrap_or(i32::MAX));
        let count = i32::from(self.cur_size) - i32::from(from);
        // LIFT: the C++ gives a negative count to `memmove` as a very large size. The port moves nothing for a
        // count of 0 or less, or for a move past the buffer.
        if let Ok(n) = usize::try_from(i32::from(low_i16(count)))
            && let Some(to) = pos.checked_add_signed(isize::from(resize))
            && pos + n <= self.buffer.len()
            && to + n <= self.buffer.len()
        {
            self.buffer.copy_within(pos..pos + n, to);
        }
        let fcount = self.fcount();
        for (i, field) in self.field.iter_mut().enumerate().take(fcount) {
            if usize::try_from(findex).ok() != Some(i)
                && field.valid
                && i32::from(field.index) >= i32::from(from)
            {
                field.index = index15(i32::from(field.index) + i32::from(resize));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    fn def(r#type: u8, db: bool) -> SyncDef {
        SyncDef {
            r#type,
            db,
            dynamic: true,
            init_update: false,
            init_size: 0,
            init_count: 0,
            max_size: 64,
            fcount: 3,
            field: vec![SyncField::default(); 3],
        }
    }

    /// The stand-in for `SyncBuffer::set`: it writes the data bytes at the body.
    fn raw(b: &mut SyncBuffer<'_>, _fd: &FieldDefView, c: SetCall<'_>, old: &mut i16) -> usize {
        if c.overwrite {
            *old = i16::try_from(c.data.len()).unwrap();
        }
        if let Some(dst) = b.buffer.get_mut(c.body..c.body + c.data.len()) {
            dst.copy_from_slice(c.data);
        }
        c.body + c.data.len()
    }

    #[test]
    fn initialize_checks_and_copies() {
        let mut b = SyncBuffer::default();
        assert!(!b.initialize(None));
        let bad = def(0, false);
        assert!(!b.initialize(Some(&bad)));
        let short = SyncDef {
            fcount: 4,
            ..def(1, false)
        };
        assert!(!b.initialize(Some(&short)));
        let d = SyncDef {
            init_size: 3,
            init_count: 1,
            ..def(2, true)
        };
        assert!(b.initialize(Some(&d)));
        assert_eq!(
            (b.cur_count, b.cur_size, b.buffer.len(), b.field.len()),
            (1, 3, 64, 3)
        );
        assert_eq!(b.db_field.as_ref().unwrap()[2].sync_count, -1);
        b.buffer[..3].copy_from_slice(&[7, 8, 9]);
        b.buffer[10] = 5;
        let mut c = SyncBuffer::default();
        assert!(c.initialize_from(&b));
        assert_eq!(
            (c.cur_size, &c.buffer[..4], c.buffer[10]),
            (3, &[7u8, 8, 9, 0][..], 0)
        );
        assert_eq!(c.db_field, b.db_field);
        assert!(!c.initialize_from(&SyncBuffer::default()));
    }

    #[test]
    fn set_new_and_overwrite_with_db() {
        let d = def(3, true);
        let mut b = SyncBuffer::default();
        assert!(b.initialize(Some(&d)));
        let fd = FieldDefView {
            id: 0x0102,
            r#type: 1,
            bit_start: 9,
            priority: 2,
        };
        let mut update = true;
        assert!(b.set(
            Some(&fd),
            1,
            Some(&[0xAA, 0xBB]),
            2,
            false,
            Some(&mut update),
            -1,
            -1,
            raw
        ));
        assert_eq!(
            (b.cur_count, b.cur_size, &b.buffer[..4]),
            (1, 4, &[2u8, 1, 0xAA, 0xBB][..])
        );
        assert_eq!(
            b.field[1],
            SyncField {
                valid: true,
                index: 0
            }
        );
        assert!(!update);
        assert!(b.set(
            Some(&fd),
            1,
            Some(&[0xCC, 0xDD]),
            2,
            false,
            Some(&mut update),
            -1,
            -1,
            raw
        ));
        // The overwrite: oldSize 2 + 2 header bytes; the size does not change.
        assert_eq!(
            (b.cur_count, b.cur_size, &b.buffer[..4]),
            (1, 4, &[2u8, 1, 0xCC, 0xDD][..])
        );
        assert!(update);
        assert_eq!(b.db_field.as_ref().unwrap()[1].sync_count, 2);
        // An init set with no initUpdate does nothing.
        assert!(b.set(Some(&fd), 0, Some(&[1]), 1, true, None, -1, -1, raw));
        assert_eq!(b.cur_count, 1);
        // The asserts.
        assert!(!b.set(None, 0, Some(&[1]), 1, false, None, -1, -1, raw));
        assert!(!b.set(Some(&fd), 3, Some(&[1]), 1, false, None, -1, -1, raw));
        assert!(!b.set(Some(&fd), 0, None, 1, false, None, -1, -1, raw));
        assert!(!b.set(Some(&fd), 0, Some(&[1]), -1, false, None, -1, -1, raw));
    }

    #[test]
    fn set_bit_header_range_and_max() {
        let d = SyncDef {
            max_size: 6,
            ..def(2, false)
        };
        let mut b = SyncBuffer::default();
        assert!(b.initialize(Some(&d)));
        let fd = FieldDefView {
            id: 1,
            r#type: 10,
            bit_start: 0x0304,
            priority: 0,
        };
        let mut update = true;
        assert!(b.set(Some(&fd), 0, Some(&[9]), 1, false, Some(&mut update), 0, 1, raw));
        assert_eq!(&b.buffer[..3], &[4, 3, 9]);
        assert_eq!(
            b.field[..2],
            [SyncField {
                valid: true,
                index: 0
            }; 2]
        );
        assert!(!b.field[2].valid);
        assert!(!update);
        // 3 + 2 + 2 = 7 > maxSize 6.
        assert!(!b.set(Some(&fd), 2, Some(&[1, 2]), 2, false, None, -1, -1, raw));
    }

    #[test]
    fn set_string_realigns_other_fields() {
        let d = def(1, false);
        let mut b = SyncBuffer::default();
        assert!(b.initialize(Some(&d)));
        let mut old = 0;
        let end = b.set_string(0, &utf16("ab\0z"), -1, 0, false, &mut old);
        assert_eq!((end, &b.buffer[..6]), (6, &[2u8, 0, 97, 0, 98, 0][..]));
        b.buffer[6] = 0x77;
        b.cur_size = 7;
        b.field[0] = SyncField {
            valid: true,
            index: 0,
        };
        b.field[1] = SyncField {
            valid: true,
            index: 6,
        };
        let end = b.set_string(0, &utf16("xyz"), 3, 0, true, &mut old);
        assert_eq!((end, old), (8, 6));
        assert_eq!(&b.buffer[..9], &[3u8, 0, 120, 0, 121, 0, 122, 0, 0x77][..]);
        assert_eq!((b.field[0].index, b.field[1].index), (0, 8));
    }

    #[test]
    fn clear_and_copy() {
        let d = def(1, true);
        let mut b = SyncBuffer::default();
        assert!(!b.clear());
        assert!(b.initialize(Some(&d)));
        b.cur_size = 3;
        b.cur_count = 1;
        b.buffer[..3].copy_from_slice(&[1, 2, 3]);
        b.field[0] = SyncField {
            valid: true,
            index: 0,
        };
        let mut out = [0u8; 4];
        assert_eq!(b.copy(None, 4, None, false), -1);
        assert_eq!(b.copy(Some(&mut out), 2, None, false), -1);
        assert_eq!(b.copy(Some(&mut out), 4, None, true), 3);
        assert_eq!(out, [1, 2, 3, 0]);
        assert_eq!(
            (b.cur_size, b.cur_count, b.field[0]),
            (0, 0, SyncField::default())
        );
        assert_eq!(b.db_field.as_ref().unwrap()[0].sync_count, 0);
        let fixed = SyncDef {
            dynamic: false,
            ..def(1, false)
        };
        let mut f = SyncBuffer::default();
        assert!(f.initialize(Some(&fixed)));
        assert!(!f.clear());
    }
}
