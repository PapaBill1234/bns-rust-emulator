//! A stand-in core for the binaries until step 3.

use contract::{CloseMode, Cx, Event, Service, ShardInfo};

// LIFT: placeholder. On this branch the `core-*` crates are empty, so a binary
// cannot name its real core type. Each `src/bin/<exe>.rs` has one line
// `type Core = Placeholder;`. In step 3 the lead changes that line to the core
// type (for example `core_lobbygate::LobbyGate`) and removes this module when no
// binary uses it.
/// A core that holds no session: it closes each accepted socket.
#[derive(Clone, Copy, Debug, Default)]
pub struct Placeholder;

impl Service for Placeholder {
    type Config = ();
    type Msg = ();
    type Job = ();

    fn new(_config: &(), _shard: ShardInfo) -> Self {
        Self
    }

    fn handle(&mut self, cx: &mut Cx<'_, (), ()>, event: Event<'_, ()>) {
        if let Event::Accepted { session, .. } = event {
            tracing::warn!(session = %session, "[placeholder], no core; close the session");
            cx.close(session, CloseMode::Abort);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::ListenerId;
    use contract::testing::{Harness, Recorded, session};

    #[test]
    fn placeholder_closes_each_accepted_session() {
        let mut h = Harness::<Placeholder>::new(&());
        let out = h.feed(Event::Accepted {
            session: session(1),
            listener: ListenerId(1),
            peer: "127.0.0.1:1".parse().unwrap(),
        });
        assert_eq!(
            out,
            vec![Recorded::Close {
                session: session(1),
                mode: CloseMode::Abort
            }]
        );
        assert!(h.packet(session(1), 1, &[]).is_empty());
    }
}
