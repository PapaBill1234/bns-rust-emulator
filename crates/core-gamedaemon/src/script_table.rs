//! `ScriptTable.cpp`: the filter set and reaction set constructors and the decision sequence search of an
//! object script.

/// PDB: `Data::FilterSet`.
// LIFT: the record pointers are kept as record keys. The filter objects come with a later card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterSet {
    /// PDB: `Data::FilterSet::_filterSetRecord`. `None` is an empty record reference.
    pub filter_set_record: Option<u64>,
    /// PDB: `Data::FilterSet::_filterRecords`. Empty is a null pointer.
    pub filter_records: Vec<u64>,
    /// PDB: `Data::FilterSet::_filters`. Empty is a null pointer.
    pub filters: Vec<u64>,
    /// PDB: `Data::FilterSet::_filterCount`.
    pub filter_count: i32,
}

impl FilterSet {
    /// PDB: `Data::FilterSet::FilterSet` (GameDaemon 0x467060). No record, no filters.
    pub fn new() -> Self {
        Self::default()
    }
}

/// PDB: `Data::ReactionSet`.
// LIFT: the record pointers are kept as record keys. The reaction objects come with a later card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReactionSet {
    /// PDB: `Data::ReactionSet::_reactionSetRecord`. `None` is an empty record reference.
    pub reaction_set_record: Option<u64>,
    /// PDB: `Data::ReactionSet::_reactionRecords`. Empty is a null pointer.
    pub reaction_records: Vec<u64>,
    /// PDB: `Data::ReactionSet::_reactions`. Empty is a null pointer.
    pub reactions: Vec<u64>,
    /// PDB: `Data::ReactionSet::_reactionCount`.
    pub reaction_count: i32,
}

impl ReactionSet {
    /// PDB: `Data::ReactionSet::ReactionSet` (GameDaemon 0x4670f0). No record, no reactions.
    pub fn new() -> Self {
        Self::default()
    }
}

/// PDB: `Data::ObjectScript::EventSearchNode`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventSearchNode<D> {
    /// PDB: `Data::ObjectScript::EventSearchNode::_event`.
    pub event: i8,
    /// PDB: `Data::ObjectScript::EventSearchNode::_decisionSequence`.
    pub decision_sequence: D,
}

/// PDB: `Data::ObjectScript` (the event search array). `D` is the decision sequence.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectScript<D> {
    /// PDB: `Data::ObjectScript::_eventNum`.
    pub event_num: i32,
    /// PDB: `Data::ObjectScript::_eventSearchArray`.
    pub event_search_array: Vec<EventSearchNode<D>>,
}

impl<D> ObjectScript<D> {
    /// PDB: `Data::ObjectScript::GetDecisionSequence` (GameDaemon 0x467380).
    ///
    /// The decision sequence of the first node of the event, else null. The C++ does not read the table
    /// reference argument.
    pub fn get_decision_sequence(&self, event: i8) -> Option<&D> {
        let n = usize::try_from(self.event_num).unwrap_or(0);
        self.event_search_array
            .iter()
            .take(n)
            .find(|node| node.event == event)
            .map(|node| &node.decision_sequence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_are_empty() {
        let f = FilterSet::new();
        assert!(f.filter_set_record.is_none() && f.filters.is_empty() && f.filter_count == 0);
        let r = ReactionSet::new();
        assert!(r.reaction_set_record.is_none() && r.reactions.is_empty() && r.reaction_count == 0);
    }

    #[test]
    fn decision_sequence_search() {
        let s = ObjectScript {
            event_num: 2,
            event_search_array: vec![
                EventSearchNode {
                    event: 3,
                    decision_sequence: 30,
                },
                EventSearchNode {
                    event: 4,
                    decision_sequence: 40,
                },
                EventSearchNode {
                    event: 5,
                    decision_sequence: 50,
                },
            ],
        };
        assert_eq!(s.get_decision_sequence(4), Some(&40));
        assert_eq!(s.get_decision_sequence(5), None);
        assert_eq!(s.get_decision_sequence(9), None);
    }
}
