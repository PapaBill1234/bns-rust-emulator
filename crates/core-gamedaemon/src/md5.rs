//! `md5.c` (lift file `md5.c`): the MD5 state of the L. Peter Deutsch MD5 code.
//!
//! LIFT: only `md5_init` has a lifted body. `md5_append`, `md5_finish` and `md5_process` are `LIFT_STUB` in the
//! lift and are not in the gd-1 scope. Thus this module ports the state and `md5_init` only.

/// PDB: `md5_state_s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Md5State {
    /// PDB: `md5_state_s::count`. The message length in bits, low word first.
    pub count: [u32; 2],
    /// PDB: `md5_state_s::abcd`. The digest buffer.
    pub abcd: [u32; 4],
    /// PDB: `md5_state_s::buf`. The block buffer.
    pub buf: [u8; 64],
}

impl Default for Md5State {
    fn default() -> Self {
        Self {
            count: [0; 2],
            abcd: [0; 4],
            buf: [0; 64],
        }
    }
}

/// The RFC 1321 start values of `abcd`.
pub const MD5_INIT_ABCD: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];

/// PDB: `md5_init` (GameDaemon 0x6ff850).
///
/// It sets `count` to 0 and `abcd` to the start values. It does not touch `buf`.
pub fn md5_init(pms: &mut Md5State) {
    pms.count = [0; 2];
    pms.abcd = MD5_INIT_ABCD;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_init_sets_start_values() {
        let mut s = Md5State {
            count: [7, 9],
            abcd: [1, 2, 3, 4],
            buf: [0xaa; 64],
        };
        md5_init(&mut s);
        assert_eq!(s.count, [0, 0]);
        assert_eq!(s.abcd, [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476]);
        assert_eq!(s.buf, [0xaa; 64]);
    }
}
