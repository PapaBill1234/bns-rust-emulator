//! `Effect.cpp` and `Effect.h` (lift files `effect_cpp_1.cpp` and `effect_h.cpp`): the remain time of a passive
//! effect, the effect list, the two property getters and the `Effect::Initialize` overloads that stop.
//!
//! LIFT: the lift splits one C++ file in two files. One module keeps them together (R15).

/// PDB: `PassiveEffect`. The fields that the ported functions read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassiveEffect {
    /// PDB: `PassiveEffect::_updateTime` (+0x78). Milliseconds since the daemon start.
    pub update_time: i64,
    /// PDB: `EffectProperty::__default__::duration` (through `PassiveEffect::_prop`). Milliseconds.
    pub duration: i32,
    /// PDB: `EffectProperty::__default__::pos` (through `PassiveEffect::_prop`).
    pub pos: i16,
    /// PDB: `EffectProperty::__default__::stack_count` (through `PassiveEffect::_prop`).
    pub stack_count: i8,
}

/// The body of the four `Effect::Initialize` overloads of `effect_h.cpp`: an error line and `false`.
fn invalid_initialize() -> bool {
    tracing::error!("== CRASH == [effect], invalid Initialize function called");
    false
}

/// The `Effect` and `PassiveEffect` items of `effect_h.cpp` and `effect_cpp_1.cpp` that have no owner type in
/// the port yet.
pub mod effect_initialize {
    /// `AlertSender::Write` of the "== CRASH == [effect], invalid Initialize function called" line.
    pub const INVALID_INITIALIZE_ALERT: &str = "== CRASH == [effect], invalid Initialize function called";

    /// PDB: `Effect::Initialize2` (GameDaemon 0x453a20).
    pub fn effect_initialize2() -> bool {
        super::invalid_initialize()
    }

    /// PDB: `Effect::Initialize3` (GameDaemon 0x453a60).
    pub fn effect_initialize3() -> bool {
        super::invalid_initialize()
    }

    /// PDB: `Effect::Initialize4` (GameDaemon 0x453aa0).
    pub fn effect_initialize4() -> bool {
        super::invalid_initialize()
    }

    /// PDB: `Effect::Initialize5` (GameDaemon 0x453ae0).
    pub fn effect_initialize5() -> bool {
        super::invalid_initialize()
    }

    /// PDB: `PassiveEffect::PassiveEffect` (GameDaemon 0x5a49b0).
    ///
    /// ❓ The lift body is `LIFT_STUB` (the process stops). The port has no body and no effect.
    pub fn passive_effect_ctor() {}

    /// PDB: `Effect::broadcast` (GameDaemon 0x5a3ca0).
    ///
    /// ❓ The lift body is `LIFT_STUB` (the process stops). The port has no body and no effect.
    pub fn effect_broadcast() {}
}

/// LIFT: the low 32 bits of an `__int64`, as a `static_cast<long>` gives them.
// PARITY: the C++ cuts the value to 32 bits.
fn low_i32(v: i64) -> i32 {
    let b = v.to_le_bytes();
    i32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

impl PassiveEffect {
    /// PDB: `PassiveEffect::GetDbIndex` (GameDaemon 0x453b20).
    pub fn get_db_index(&self) -> i16 {
        self.pos
    }

    /// PDB: `PassiveEffect::GetStackCount` (GameDaemon 0x453b30).
    pub fn get_stack_count(&self) -> i8 {
        self.stack_count
    }

    /// PDB: `PassiveEffect::GetRemainDuration` (GameDaemon 0x5a62a0).
    ///
    /// `now` is `GetTickCount64() - Daemon::Instance->StartSystemTick64` (R5: the caller gives `cx.now`). The
    /// elapsed time is cut down to a 100 ms step. The `wchar_t *` argument is not used.
    pub fn get_remain_duration(&self, now: i64) -> i32 {
        let elapsed = low_i32(now.wrapping_sub(self.update_time) / 100).wrapping_mul(100);
        let remain = self.duration.wrapping_sub(elapsed);
        if remain < 0 {
            return 0;
        }
        remain
    }
}

/// PDB: `EffectList`. The list of the passive effects of an owner.
///
/// LIFT: the C++ list is a doubly linked list of `EffectNode` with a sentinel head node (an `EffectNode` from
/// `Memory::_Manager[2]`). The port keeps the effects in a `Vec` in list order. `P` is the effect handle (the C++
/// `PassiveEffect *`). `Insert` and `Delete` (0x5b4910, 0x5b4990) come with later cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectList<P> {
    /// LIFT: the effects of the nodes after `EffectList::head` (PDB `EffectNode::effectData`), in list order.
    pub nodes: Vec<P>,
}

impl<P> Default for EffectList<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P> EffectList<P> {
    /// PDB: `EffectList::EffectList` (GameDaemon 0x5b4870). The list starts empty: the head links to itself.
    // LIFT: the C++ allocates the head node here. The port needs no head node. The C++ does not test the
    // allocation for null; the Rust allocator stops the process on an out-of-memory error.
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    /// PDB: `EffectList::Clear` (GameDaemon 0x5b49f0). It frees all nodes after the head. The effects stay
    /// alive: the C++ clears `effectData` and does not delete the effect.
    pub fn clear(&mut self) {
        self.nodes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_list_new_is_empty() {
        let list: EffectList<u32> = EffectList::new();
        assert!(list.nodes.is_empty());
        assert_eq!(EffectList::<u32>::default(), list);
    }

    #[test]
    fn effect_list_clear() {
        let mut list = EffectList {
            nodes: vec![3_u32, 1, 2],
        };
        list.clear();
        assert!(list.nodes.is_empty());
        list.clear();
        assert!(list.nodes.is_empty());
    }

    #[test]
    fn get_remain_duration_steps() {
        let e = PassiveEffect {
            update_time: 1000,
            duration: 5000,
            ..Default::default()
        };
        assert_eq!(e.get_remain_duration(1000), 5000);
        assert_eq!(e.get_remain_duration(1099), 5000);
        assert_eq!(e.get_remain_duration(1150), 4900);
    }

    #[test]
    fn get_remain_duration_expired() {
        let e = PassiveEffect {
            update_time: 1000,
            duration: 5000,
            ..Default::default()
        };
        assert_eq!(e.get_remain_duration(6000), 0);
        assert_eq!(e.get_remain_duration(9000), 0);
    }

    #[test]
    fn get_db_index_and_stack_count() {
        let e = PassiveEffect {
            pos: 7,
            stack_count: 3,
            ..Default::default()
        };
        assert_eq!(e.get_db_index(), 7);
        assert_eq!(e.get_stack_count(), 3);
        assert_eq!(PassiveEffect::default().get_db_index(), 0);
        assert_eq!(PassiveEffect::default().get_stack_count(), 0);
    }

    #[test]
    fn invalid_initialize_overloads() {
        assert!(!effect_initialize::effect_initialize2());
        assert!(!effect_initialize::effect_initialize3());
        assert!(!effect_initialize::effect_initialize4());
        assert!(!effect_initialize::effect_initialize5());
        assert_eq!(
            effect_initialize::INVALID_INITIALIZE_ALERT,
            "== CRASH == [effect], invalid Initialize function called"
        );
        effect_initialize::passive_effect_ctor();
        effect_initialize::effect_broadcast();
    }
}
