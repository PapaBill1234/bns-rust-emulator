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

/// LIFT: a non-null Windows `HANDLE` of an event. The host makes and waits on the event. The core only stores it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventHandle(pub u64);

/// LIFT: a Win32 error code (`GetLastError()`) of a file call that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IoError(pub u32);

/// PDB: `LogArchiveWriteBuffer`. Mode 0 gathers network records (`_pWsaBufs` is set). Mode 1 gathers file
/// bytes (`_pWsaBufs` is null).
// LIFT: the char chunk (`_pBufferChunkHead`) is a `Vec`. The chunk size (`_currBufferChunkSize`) is its length.
// The WSABUF list (`_pWsaBufs`) is `records`: one `Vec` for each WSABUF (`None` is the null pointer of mode 1).
// Override `r4-gd-4.tsv` names the push, clear and grow members as replaced by `Vec`. The helpers below are those
// `Vec` steps, because the file manager of this crate needs them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogArchiveWriteBuffer {
    /// PDB: `_mode`. 0 = network, 1 = file.
    pub mode: i32,
    /// PDB: `_maxBufferChunkSize`.
    pub max_buffer_chunk_size: u32,
    /// PDB: `_maxBufferCount`.
    pub max_buffer_count: u32,
    /// The bytes from `_pBufferChunkHead` to `_pBufferChunkTail`.
    pub chunk: Vec<u8>,
    /// PDB: `_pWsaBufs` (the first `_currBufferCount` entries). `None` is the null pointer.
    pub records: Option<Vec<Vec<u8>>>,
    /// PDB: `_currBufferCount`.
    pub curr_buffer_count: u32,
}

impl LogArchiveWriteBuffer {
    /// PDB: `LogArchiveWriteBuffer::LogArchiveWriteBuffer` (GameDaemon 0x6d8560). A chunk of 0x10000 bytes and,
    /// in mode 0, a list of 16 WSABUFs.
    // LIFT: the 2 allocation failure branches (log and alert, then go on with a null pointer) cannot happen in
    // Rust. `Vec` allocation aborts the process.
    pub fn new(mode: i32) -> Self {
        Self {
            mode,
            max_buffer_chunk_size: 0x1_0000,
            max_buffer_count: 0x10,
            chunk: Vec::with_capacity(0x1_0000),
            records: (mode == 0).then(|| Vec::with_capacity(0x10)),
            curr_buffer_count: 0,
        }
    }

    /// PDB: `_currBufferChunkSize`.
    pub fn curr_buffer_chunk_size(&self) -> u32 {
        u32::try_from(self.chunk.len()).unwrap_or(u32::MAX)
    }

    /// LIFT: the doubling loop of `PushFileData` and `PushNetworkData` (the C++ calls `growBufferChunkSize`).
    fn grow_for(&mut self, size: u32) {
        if u64::from(self.curr_buffer_chunk_size()) + u64::from(size) >= u64::from(self.max_buffer_chunk_size)
        {
            let mut new_size = self.max_buffer_chunk_size.saturating_mul(2);
            while u64::from(size) + u64::from(self.curr_buffer_chunk_size()) >= u64::from(new_size)
                && new_size < u32::MAX
            {
                new_size = new_size.saturating_mul(2);
            }
            self.max_buffer_chunk_size = new_size;
        }
    }

    /// LIFT: the `Vec` step of `LogArchiveWriteBuffer::PushFileData` (GameDaemon 0x6d8860). An empty or too big
    /// record, or a network buffer, gives `false`.
    pub fn push_file_data(&mut self, data: &[u8]) -> bool {
        let size = u32::try_from(data.len())
            .ok()
            .filter(|&s| i32::try_from(s).is_ok_and(|s| s > 0));
        let Some(size) = size else {
            tracing::error!(
                "== CRASH == [log archive], invalid parameter, pBuffer:0x{:p}, bufferSize:{}",
                data.as_ptr(),
                data.len()
            );
            return false;
        };
        if self.mode != 1 {
            tracing::error!(
                "== CRASH == [log archive], invalid buffer, mode:{}, pBufferChunkTail:0x{:p}",
                self.mode,
                self.chunk.as_ptr()
            );
            return false;
        }
        self.grow_for(size);
        self.chunk.extend_from_slice(data);
        self.curr_buffer_count = self.curr_buffer_count.wrapping_add(1);
        true
    }

    /// LIFT: the `Vec` step of `LogArchiveWriteBuffer::PushNetworkData` (GameDaemon 0x6d8650). A record of 6 to
    /// 0x2000 bytes goes in a network buffer.
    pub fn push_network_data(&mut self, data: &[u8]) -> bool {
        let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
        if size.wrapping_sub(6) > 0x1FFA {
            tracing::error!(
                "== CRASH == [log archive], invalid parameter, pBuffer:0x{:p}, bufferSize:{}",
                data.as_ptr(),
                data.len()
            );
            return false;
        }
        let mode = self.mode;
        let Some(records) = self.records.as_mut().filter(|_| mode == 0) else {
            tracing::error!("== CRASH == [log archive], invalid buffer, mode:{mode}, pWsaBufs: null");
            return false;
        };
        records.push(data.to_vec());
        self.grow_for(size);
        self.chunk.extend_from_slice(data);
        if self.curr_buffer_count >= self.max_buffer_count {
            self.max_buffer_count = self.max_buffer_count.saturating_mul(2);
        }
        self.curr_buffer_count = self.curr_buffer_count.wrapping_add(1);
        true
    }

    /// LIFT: the `Vec` step of `LogArchiveWriteBuffer::ClearFileBuffer` (GameDaemon 0x6d8aa0).
    pub fn clear_file_buffer(&mut self) -> bool {
        if self.mode != 1 {
            tracing::error!(
                "== CRASH == [log archive], invalid buffer, mode:{}, pBufferChunkHead:0x{:p}",
                self.mode,
                self.chunk.as_ptr()
            );
            return false;
        }
        self.chunk.clear();
        self.curr_buffer_count = 0;
        true
    }

    /// LIFT: the `Vec` step of `LogArchiveWriteBuffer::ClearNetworkBuffer` (GameDaemon 0x6d89e0).
    pub fn clear_network_buffer(&mut self) -> bool {
        let mode = self.mode;
        let Some(records) = self.records.as_mut().filter(|_| mode == 0) else {
            tracing::error!("== CRASH == [log archive], invalid buffer, mode:{mode}, pWsaBufs: null");
            return false;
        };
        records.clear();
        self.chunk.clear();
        self.curr_buffer_count = 0;
        true
    }
}

/// PDB: `LogArchiveWriteContext`. It holds the 2 write buffers of a log file (or of the network link).
// LIFT: the `_OVERLAPPED` base is `offset` (the file position of the next write), `event` (`hEvent`) and
// `pending`. The host call is a synchronous write. Its result waits in `pending` until `GetOverlappedResult`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogArchiveWriteContext {
    /// PDB `_status`. See [`write_status`].
    pub status: i32,
    /// PDB: `_mode`. 0 = network, 1 = file.
    pub mode: i32,
    /// PDB: `_pWriteBuffers`. `None` is the null pointer of a failed allocation.
    pub write_buffers: [Option<LogArchiveWriteBuffer>; 2],
    /// PDB: `_OVERLAPPED::Offset` and `OffsetHigh`. The file position of the next write.
    pub offset: u64,
    /// PDB: `_OVERLAPPED::hEvent`.
    pub event: Option<EventHandle>,
    /// LIFT: the result of the write that `WriteToFile` started. `GetOverlappedResult` takes it.
    pub pending: Option<Result<u32, IoError>>,
}

impl LogArchiveWriteContext {
    /// PDB: `LogArchiveWriteContext::LogArchiveWriteContext` (GameDaemon 0x6d8de0). The status is idle (2). Two
    /// buffers of the mode.
    pub fn new(mode: i32) -> Self {
        Self {
            status: write_status::IDLE,
            mode,
            write_buffers: [
                Some(LogArchiveWriteBuffer::new(mode)),
                Some(LogArchiveWriteBuffer::new(mode)),
            ],
            offset: 0,
            event: None,
            pending: None,
        }
    }

    /// LIFT: the inline test `_status != 0 ? _pWriteBuffers[0] : _pWriteBuffers[1]` of the file manager: the index
    /// of the buffer that gathers new data. It is the other buffer than [`Self::get_writing_buffer`] gives.
    pub fn gathering_index(&self) -> usize {
        usize::from(self.status == write_status::WRITE_0)
    }

    /// LIFT: the gathering buffer (see [`Self::gathering_index`]). `None` is a null buffer pointer.
    pub fn gathering_buffer(&self) -> Option<&LogArchiveWriteBuffer> {
        self.write_buffers.get(self.gathering_index())?.as_ref()
    }

    /// LIFT: the gathering buffer, to change.
    pub fn gathering_buffer_mut(&mut self) -> Option<&mut LogArchiveWriteBuffer> {
        let index = self.gathering_index();
        self.write_buffers.get_mut(index)?.as_mut()
    }

    /// LIFT: the buffer that [`Self::get_writing_buffer`] selects, to change. It logs the same line for the idle
    /// state.
    pub fn writing_buffer_mut(&mut self) -> Option<&mut LogArchiveWriteBuffer> {
        let index = self.get_writing_buffer()?;
        self.write_buffers.get_mut(index)?.as_mut()
    }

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
            ..Default::default()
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
        let mut c = LogArchiveWriteContext {
            status: 3,
            ..Default::default()
        };
        assert!(!c.switch_status());
        assert_eq!(c.status, 3);
    }

    #[test]
    fn writing_buffer_follows_status() {
        let index = |status| {
            LogArchiveWriteContext {
                status,
                ..Default::default()
            }
            .get_writing_buffer()
        };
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
