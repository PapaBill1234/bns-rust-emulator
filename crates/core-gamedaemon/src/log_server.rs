//! The packet dispatch of the log server link and the log agent link, and the double buffer state of
//! `LogArchiveWriteContext` (C++ `logserver.cpp`, `logagent.cpp`, `logarchivecontext.cpp`).
//!
//! The socket parts (overlapped send and receive, buffers, blocking connect) are host work. The
//! override file `r4-gd-4.tsv` names them.

/// The state of the two write buffers of `LogArchiveWriteContext::_status`.
pub mod write_status {
    /// The core writes into buffer 0. Buffer 1 is on the wire.
    pub const WRITE_0: i32 = 0;
    /// The core writes into buffer 1. Buffer 0 is on the wire.
    pub const WRITE_1: i32 = 1;
    /// No buffer is on the wire. `GetWritingBuffer` refuses this state.
    pub const IDLE: i32 = 2;
}

/// LIFT: the part of `LogArchiveWriteContext` that the ported fns use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogArchiveWriteContext {
    /// PDB `_status`. See [`write_status`].
    pub status: i32,
}

impl LogArchiveWriteContext {
    /// PDB: `LogArchiveWriteContext::SwitchStatus` (GameDaemon 0x6d8f20).
    pub fn switch_status(&mut self) -> bool {
        match self.status {
            write_status::WRITE_0 => {
                self.status = write_status::WRITE_1;
                true
            }
            write_status::WRITE_1 | write_status::IDLE => {
                self.status = write_status::WRITE_0;
                true
            }
            status => {
                tracing::error!("== CRASH == [log archive], invalid status, status:{}", status);
                false
            }
        }
    }

    /// PDB: `LogArchiveWriteContext::GetWritingBuffer` (GameDaemon 0x6d8fa0).
    ///
    /// Gives the index into `_pWriteBuffers`. `None` is the C++ null in the idle state.
    pub fn get_writing_buffer(&self) -> Option<usize> {
        if self.status == write_status::IDLE {
            tracing::error!(
                "== CRASH == [log archive], invalid status, status:{}",
                write_status::IDLE
            );
            return None;
        }
        Some(usize::from(self.status != write_status::WRITE_0))
    }
}

/// PDB `LogServerSessionHandler`: the 4 packet handlers of the log server link.
///
/// // ❓ The handler bodies are not in the gd-4 scope. The seam gives their result.
pub trait LogServerSessionHandler {
    /// PDB `LogServerSessionHandler::HandleVersionNotifyPacket` (command 0).
    fn handle_version_notify_packet(&mut self, packet: &[u8]) -> bool;
    /// PDB `LogServerSessionHandler::HandleInitAckPacket` (command 2).
    fn handle_init_ack_packet(&mut self, packet: &[u8]) -> bool;
    /// PDB `LogServerSessionHandler::HandlePingAckPacket` (command 6).
    fn handle_ping_ack_packet(&mut self, packet: &[u8]) -> bool;
    /// PDB `LogServerSessionHandler::HandleControlRequeryNotifyPacket` (command 7).
    fn handle_control_requery_notify_packet(&mut self, packet: &[u8]) -> bool;
}

/// PDB `LogAgentPacketHandler`: the packet handler of the log agent link.
///
/// // ❓ The handler body is not in the gd-4 scope. The seam gives its result.
pub trait LogAgentPacketHandler {
    /// PDB `LogAgentPacketHandler::HandleLogdAckPacket` (command 1).
    fn handle_logd_ack_packet(&mut self, packet: &[u8]) -> bool;
}

/// The command byte of a log link packet: the byte after the 2 byte size. A short packet gives
/// `None`.
fn command_of(packet: &[u8]) -> Option<u8> {
    packet.get(2).copied()
}

/// Logs the C++ "invalid packet command" line. The command prints as a signed char.
fn invalid_command(command: u8) -> bool {
    // ❓ HR hides the format string. The text is assumed (lift logserver.cpp:328).
    tracing::error!("invalid packet command {}", i8::from_le_bytes([command]));
    false
}

/// PDB: `LogServer::HandlePacket` (GameDaemon 0x6bb0a0).
///
/// `packet` is the whole frame `[size u16][command u8]...`.
pub fn log_server_handle_packet<H: LogServerSessionHandler>(handler: &mut H, packet: &[u8]) -> bool {
    // PARITY: the C++ reads the byte at +2 with no length check. A packet shorter than 3 bytes is
    // an invalid command here.
    match command_of(packet) {
        Some(0) => handler.handle_version_notify_packet(packet),
        Some(2) => handler.handle_init_ack_packet(packet),
        Some(6) => handler.handle_ping_ack_packet(packet),
        Some(7) => handler.handle_control_requery_notify_packet(packet),
        Some(command) => invalid_command(command),
        None => invalid_command(0xFF),
    }
}

/// PDB: `LogAgent::HandlePacket` (GameDaemon 0x6bb200).
///
/// `packet` is the whole frame `[size u16][command u8]...`.
pub fn log_agent_handle_packet<H: LogAgentPacketHandler>(handler: &mut H, packet: &[u8]) -> bool {
    match command_of(packet) {
        Some(1) => handler.handle_logd_ack_packet(packet),
        Some(command) => invalid_command(command),
        None => invalid_command(0xFF),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Calls(Vec<u8>);

    impl LogServerSessionHandler for Calls {
        fn handle_version_notify_packet(&mut self, _: &[u8]) -> bool {
            self.0.push(0);
            true
        }
        fn handle_init_ack_packet(&mut self, _: &[u8]) -> bool {
            self.0.push(2);
            true
        }
        fn handle_ping_ack_packet(&mut self, _: &[u8]) -> bool {
            self.0.push(6);
            true
        }
        fn handle_control_requery_notify_packet(&mut self, _: &[u8]) -> bool {
            self.0.push(7);
            false
        }
    }

    impl LogAgentPacketHandler for Calls {
        fn handle_logd_ack_packet(&mut self, _: &[u8]) -> bool {
            self.0.push(1);
            true
        }
    }

    #[test]
    fn switch_status_cycles() {
        let mut c = LogArchiveWriteContext {
            status: write_status::WRITE_0,
        };
        assert!(c.switch_status());
        assert_eq!(c.status, write_status::WRITE_1);
        assert!(c.switch_status());
        assert_eq!(c.status, write_status::WRITE_0);
        c.status = write_status::IDLE;
        assert!(c.switch_status());
        assert_eq!(c.status, write_status::WRITE_0);
    }

    #[test]
    fn switch_status_refuses_bad_state() {
        let mut c = LogArchiveWriteContext { status: 3 };
        assert!(!c.switch_status());
        assert_eq!(c.status, 3);
    }

    #[test]
    fn writing_buffer_follows_status() {
        let index = |status| LogArchiveWriteContext { status }.get_writing_buffer();
        assert_eq!(index(write_status::WRITE_0), Some(0));
        assert_eq!(index(write_status::WRITE_1), Some(1));
        assert_eq!(index(5), Some(1));
        assert_eq!(index(write_status::IDLE), None);
    }

    #[test]
    fn log_server_dispatches_known_commands() {
        let mut calls = Calls::default();
        for command in [0, 2, 6] {
            assert!(log_server_handle_packet(&mut calls, &[3, 0, command]));
        }
        assert!(!log_server_handle_packet(&mut calls, &[3, 0, 7]));
        assert_eq!(calls.0, [0, 2, 6, 7]);
    }

    #[test]
    fn log_server_refuses_other_commands() {
        let mut calls = Calls::default();
        for command in [1, 3, 8, 0x80] {
            assert!(!log_server_handle_packet(&mut calls, &[3, 0, command]));
        }
        assert!(!log_server_handle_packet(&mut calls, &[2, 0]));
        assert!(calls.0.is_empty());
    }

    #[test]
    fn log_agent_dispatches_command_1_only() {
        let mut calls = Calls::default();
        assert!(log_agent_handle_packet(&mut calls, &[3, 0, 1]));
        for command in [0, 2, 3] {
            assert!(!log_agent_handle_packet(&mut calls, &[3, 0, command]));
        }
        assert_eq!(calls.0, [1]);
    }
}
