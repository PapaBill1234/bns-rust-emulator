//! The echo service: it sends each packet back.

use contract::{Cx, Event, Service, ShardInfo};

use crate::script::{ClientCx, ClientScript};

// LIFT: the command id of the echo packets. Not a C++ packet.
/// The command id that [`EchoScript`] sends.
pub const ECHO_CMD: u16 = 0x00E0;

/// A service with no state: each packet goes back to its sender.
#[derive(Clone, Copy, Debug, Default)]
pub struct Echo;

impl Service for Echo {
    type Config = ();
    type Msg = ();
    type Job = ();

    fn new(_config: &(), _shard: ShardInfo) -> Self {
        Self
    }

    fn handle(&mut self, cx: &mut Cx<'_, (), ()>, event: Event<'_, ()>) {
        if let Event::Packet { session, frame } = event {
            // The body came in under the limit, so it goes out under the limit.
            let _ = cx
                .out
                .send_with(session, frame.cmd, |w| w.put(frame.body).map(|_| ()));
        }
    }
}

/// A client that sends a packet, checks the echo, waits, and sends again.
#[derive(Clone, Copy, Debug)]
pub struct EchoScript {
    /// The wait between an echo and the next packet, in milliseconds.
    pub interval_ms: u64,
    /// The body length in bytes (4 or more: the body starts with a counter).
    pub body_len: usize,
}

impl Default for EchoScript {
    fn default() -> Self {
        Self {
            interval_ms: 1_000,
            body_len: 32,
        }
    }
}

/// The data of one echo client.
#[derive(Clone, Copy, Debug, Default)]
pub struct EchoState {
    seq: u32,
    replies: u64,
}

impl EchoScript {
    fn send(&self, state: &mut EchoState, cx: &mut ClientCx<'_>) {
        state.seq = state.seq.wrapping_add(1);
        let (seq, pad) = (state.seq, self.body_len.saturating_sub(4));
        cx.send(ECHO_CMD, |w| {
            w.u32(seq)?;
            for _ in 0..pad {
                w.u8(0xEC)?;
            }
            Ok(())
        });
    }
}

impl ClientScript for EchoScript {
    type State = EchoState;

    fn on_open(&self, state: &mut EchoState, cx: &mut ClientCx<'_>) {
        self.send(state, cx);
    }

    fn on_reply(&self, state: &mut EchoState, cx: &mut ClientCx<'_>, cmd: u16, body: &[u8]) {
        let seq_ok = body.get(..4) == Some(&state.seq.to_le_bytes()[..]);
        if cmd != ECHO_CMD || !seq_ok || body.len() != self.body_len.max(4) {
            cx.fail();
        }
        state.replies += 1;
        cx.wake_in(self.interval_ms);
    }

    fn on_wake(&self, state: &mut EchoState, cx: &mut ClientCx<'_>) {
        self.send(state, cx);
    }

    fn is_ready(&self, state: &EchoState) -> bool {
        state.replies > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::testing::{Harness, Recorded, session};

    #[test]
    fn echo_sends_the_packet_back() {
        let mut h = Harness::<Echo>::new(&());
        let out = h.packet(session(3), 9, &[1, 2, 3]);
        assert_eq!(
            out,
            vec![Recorded::Send {
                session: session(3),
                cmd: 9,
                body: vec![1, 2, 3]
            }]
        );
    }
}
