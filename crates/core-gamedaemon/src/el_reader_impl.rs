//! `ElReaderImpl.cpp` (lift file `elreaderimpl.cpp`): the name lookups of the XML element reader of the data
//! files.

use crate::wide::wcsicmp;

/// PDB: `DrSubDef`. The view holds only the name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrSubDef {
    /// PDB: `DrSubDef::name` (+0).
    pub name: Vec<u16>,
}

/// PDB: `DrEl`. The header of each data record (size 0x6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrEl {
    /// PDB: `DrEl::type` (+0).
    pub r#type: i8,
    /// PDB: `DrEl::subtype` (+2).
    pub subtype: i16,
    /// PDB: `DrEl::size` (+4). The size of the full record in bytes.
    pub size: u16,
}

impl DrEl {
    /// LIFT: the `size` field of the record header at the start of `record` (bytes 4 and 5). A short record gives 0.
    pub fn size_of_record(record: &[u8]) -> u16 {
        record.get(4..6).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    }
}

/// PDB: `DrElBodyDef`. The view holds the attribute list and the sub list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrElBodyDef {
    /// PDB: `DrElBodyDef::attr` (+0).
    pub attr: Vec<DrAttrDef>,
    /// PDB: `DrElBodyDef::attrcount` (+24).
    pub attrcount: i16,
    /// PDB: `DrElBodyDef::sub` (+8).
    pub sub: Vec<DrSubDef>,
    /// PDB: `DrElBodyDef::subcount` (+26).
    pub subcount: i16,
}

/// PDB: `DrElDef`. The view holds the name and the body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrElDef {
    /// PDB: `DrElDef::name` (+0).
    pub name: Vec<u16>,
    /// PDB: `DrElDef::body` (+16).
    pub body: DrElBodyDef,
}

/// PDB: `DrTableDef`. The view holds the name and the element list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrTableDef {
    /// PDB: `DrTableDef::name` (+0).
    pub name: Vec<u16>,
    /// PDB: `DrTableDef::el` (+16).
    pub el: Vec<DrElDef>,
    /// PDB: `DrTableDef::elcount` (+24).
    pub elcount: i8,
}

/// PDB: `DrAttrDef`. The view holds the name, the sequence names and the record offset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrAttrDef {
    /// PDB: `DrAttrDef::name` (+0).
    pub name: Vec<u16>,
    /// PDB: `DrAttrDef::seq` (+56).
    pub seq: Vec<Vec<u16>>,
    /// PDB: `DrAttrDef::seqcount` (+64).
    pub seqcount: i16,
    /// PDB: `DrAttrDef::offset` (+72). The offset of the value in the record.
    pub offset: u16,
}

/// LIFT: the name at `index` of a list, or an empty name past the end (the C++ reads with no check).
fn name_at<T>(list: &[T], index: usize, name: impl Fn(&T) -> &[u16]) -> &[u16] {
    list.get(index).map_or(&[], name)
}

/// LIFT: write a little-endian `i16` at the start of `elbuf`. A short buffer gets no write.
fn write_i16(elbuf: &mut [u8], value: i16) {
    if let Some(dst) = elbuf.get_mut(..2) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
}

/// PDB: `DrElReaderImpl`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrElReaderImpl {
    /// PDB: `DrElReaderImpl::_tabledefs` (+8). `None` is a null entry.
    pub tabledefs: Vec<Option<DrTableDef>>,
    /// PDB: `DrElReaderImpl::_tabledefcount` (+16).
    pub tabledefcount: i16,
    // LIFT: `_scriptdef` (+24) has no user in the ported functions. The port does not keep it.
    /// PDB: `DrElReaderImpl::_uselowmemory` (+32).
    pub uselowmemory: bool,
}

impl DrElReaderImpl {
    /// PDB: `DrElReaderImpl::DrElReaderImpl` (GameDaemon 0x6ee840). No table defs, no script def, no low memory.
    pub fn new() -> Self {
        Self::default()
    }

    /// PDB: `DrElReaderImpl::findSubtype` (GameDaemon 0x6ee200). The index of the sub with the name (no case), or
    /// -1.
    pub fn find_subtype(&self, subtype: &[u16], eldef: &DrElDef) -> i16 {
        let body = &eldef.body;
        (0..body.subcount)
            .find(|&i| wcsicmp(subtype, name_at(&body.sub, i.cast_unsigned().into(), |s| &s.name)) == 0)
            .unwrap_or(-1)
    }

    /// PDB: `DrElReaderImpl::findEltype` (GameDaemon 0x6ee280). The index of the element with the name (no case),
    /// or -1.
    pub fn find_eltype(&self, eltype: &[u16], tabledef: &DrTableDef) -> i8 {
        (0..tabledef.elcount)
            .find(|&i| {
                wcsicmp(
                    eltype,
                    name_at(&tabledef.el, i.cast_unsigned().into(), |e| &e.name),
                ) == 0
            })
            .unwrap_or(-1)
    }

    /// PDB: `DrElReaderImpl::findTableType` (GameDaemon 0x6ee2f0). The index of the table def with the name (no
    /// case), or -1. A null entry does not match.
    pub fn find_table_type(&self, tabletype: &[u16]) -> i16 {
        (0..self.tabledefcount)
            .find(|&i| {
                let index = usize::from(i.cast_unsigned());
                matches!(self.tabledefs.get(index), Some(Some(def)) if wcsicmp(tabletype, &def.name) == 0)
            })
            .unwrap_or(-1)
    }

    /// PDB: `DrElReaderImpl::findSeqstr` (GameDaemon 0x6ee370). The index of the sequence name (no case), or -1.
    pub fn find_seqstr(&self, value: &[u16], seq: &[Vec<u16>], seqcount: i8) -> i8 {
        (0..seqcount)
            .find(|&i| wcsicmp(name_at(seq, i.cast_unsigned().into(), |s| s), value) == 0)
            .unwrap_or(-1)
    }

    /// PDB: `DrElReaderImpl::readSeq` (GameDaemon 0x6ee3d0). It writes the sequence index as one byte to `elbuf`
    /// and to `out`. A sequence of more than 127 names fails.
    pub fn read_seq(
        &self,
        elbuf: &mut [u8],
        value: &[u16],
        attrdef: &DrAttrDef,
        out: Option<&mut i8>,
    ) -> bool {
        if attrdef.seqcount > 127 {
            return false;
        }
        // LIFT: the C++ `char` index stops when it wraps to a negative value. With 127 names or less the loop
        // ends at `seqcount` first.
        let Some(i) = (0..attrdef.seqcount).find(|&i| {
            wcsicmp(
                name_at(&attrdef.seq, usize::from(i.cast_unsigned()), |s| s),
                value,
            ) == 0
        }) else {
            return false;
        };
        let index = i8::try_from(i).unwrap_or(-1);
        if let Some(dst) = elbuf.first_mut() {
            *dst = index.cast_unsigned();
        }
        if let Some(out) = out {
            *out = index;
        }
        true
    }

    /// PDB: `DrElReaderImpl::readSeq16` (GameDaemon 0x6ee470). It writes the sequence index as a `short` to
    /// `elbuf` and to `out`.
    pub fn read_seq16(
        &self,
        elbuf: &mut [u8],
        value: &[u16],
        attrdef: &DrAttrDef,
        out: Option<&mut i16>,
    ) -> bool {
        let Some(i) = Self::seq_index(value, attrdef) else {
            return false;
        };
        write_i16(elbuf, i);
        if let Some(out) = out {
            *out = i;
        }
        true
    }

    /// PDB: `DrElReaderImpl::readPropField` (GameDaemon 0x6ee520). It writes the sequence index as a `short` to
    /// `elbuf`.
    pub fn read_prop_field(&self, elbuf: &mut [u8], value: &[u16], attrdef: &DrAttrDef) -> bool {
        let Some(i) = Self::seq_index(value, attrdef) else {
            return false;
        };
        write_i16(elbuf, i);
        true
    }

    /// LIFT: the `short` search loop of `readSeq16` and `readPropField` (the same inlined code in both bodies).
    fn seq_index(value: &[u16], attrdef: &DrAttrDef) -> Option<i16> {
        (0..attrdef.seqcount).find(|&i| {
            wcsicmp(
                name_at(&attrdef.seq, usize::from(i.cast_unsigned()), |s| s),
                value,
            ) == 0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::utf16;

    fn attr(names: &[&str]) -> DrAttrDef {
        DrAttrDef {
            seq: names.iter().map(|n| utf16(n)).collect(),
            seqcount: i16::try_from(names.len()).unwrap_or(0),
            ..DrAttrDef::default()
        }
    }

    #[test]
    fn new_state() {
        let r = DrElReaderImpl::new();
        assert!(r.tabledefs.is_empty() && r.tabledefcount == 0 && !r.uselowmemory);
    }

    #[test]
    fn find_lookups() {
        let el = DrElDef {
            name: utf16("record"),
            body: DrElBodyDef {
                sub: vec![
                    DrSubDef { name: utf16("melee") },
                    DrSubDef {
                        name: utf16("ranged"),
                    },
                ],
                subcount: 2,
                ..DrElBodyDef::default()
            },
        };
        let table = DrTableDef {
            name: utf16("npc"),
            el: vec![el.clone()],
            elcount: 1,
        };
        let r = DrElReaderImpl {
            tabledefs: vec![None, Some(table.clone())],
            tabledefcount: 2,
            uselowmemory: false,
        };
        assert_eq!(r.find_subtype(&utf16("RANGED"), &el), 1);
        assert_eq!(r.find_subtype(&utf16("magic"), &el), -1);
        assert_eq!(r.find_eltype(&utf16("Record"), &table), 0);
        assert_eq!(r.find_eltype(&utf16("x"), &table), -1);
        assert_eq!(r.find_table_type(&utf16("NPC")), 1);
        assert_eq!(r.find_table_type(&utf16("item")), -1);
        let seq = attr(&["a", "b"]).seq;
        assert_eq!(r.find_seqstr(&utf16("B"), &seq, 2), 1);
        assert_eq!(r.find_seqstr(&utf16("B"), &seq, 1), -1);
    }

    #[test]
    fn read_seq_writes_index() {
        let r = DrElReaderImpl::new();
        let a = attr(&["none", "fire", "ice"]);
        let mut buf = [0u8; 2];
        let mut out = 0i8;
        assert!(r.read_seq(&mut buf, &utf16("ICE"), &a, Some(&mut out)));
        assert_eq!((buf[0], out), (2, 2));
        assert!(!r.read_seq(&mut buf, &utf16("wind"), &a, None));
        let big = DrAttrDef {
            seqcount: 128,
            ..DrAttrDef::default()
        };
        assert!(!r.read_seq(&mut buf, &utf16("x"), &big, None));
    }

    #[test]
    fn read_seq16_and_prop_field() {
        let r = DrElReaderImpl::new();
        let a = attr(&["x", "y"]);
        let mut buf = [0xFFu8; 2];
        let mut out = 0i16;
        assert!(r.read_seq16(&mut buf, &utf16("Y"), &a, Some(&mut out)));
        assert_eq!((buf, out), ([1, 0], 1));
        assert!(!r.read_seq16(&mut buf, &utf16("z"), &a, None));
        let mut buf = [0xFFu8; 2];
        assert!(r.read_prop_field(&mut buf, &utf16("x"), &a));
        assert_eq!(buf, [0, 0]);
        assert!(!r.read_prop_field(&mut buf, &utf16("z"), &a));
    }
}
