//! `LogArchiveFileManager` and `LogArchiveFileContext` (lift file `logarchivefilemanager.cpp`). The manager keeps
//! 2 log files (log id 1 and 2) with a double write buffer each. It names the files, splits them and writes them.
//!
//! | C++ | Rust |
//! | --- | --- |
//! | `CreateFileW`, `WriteFile` (overlapped), `GetOverlappedResult`, `CloseHandle`, `GetFileSize` | [`LogArchiveIo`] (R5: no file in a core). |
//! | `GetLocalTime` | [`LogArchiveIo::get_local_time`]. |
//! | `ResetEvent` | [`LogArchiveIo::reset_event`]. |
//! | `Log::Write` and `AlertSender::Write` | One `tracing::error!` (rules.tsv: tracing replaces both). |
//! | `LogArchiveUtil::ConvertNetDataToFileData` (a lift stub) and `LOGFORMAT_LIST` | A closure that the caller gives. |
//!
//! The overlapped write is a synchronous [`LogArchiveIo::write_file`]. Its result waits in
//! [`LogArchiveWriteContext::pending`] until `WriteComplete` or `waitComplete` takes it (`GetOverlappedResult`).
//! The file names, the file bytes (a UTF-8 signature, then the records), the split rules and the log texts follow
//! the C++.
//!
//! ❓ The log texts are the lift stand-ins (the exe texts of `pipe.chReply[3652..4060]` are not read).
//! ❓ `LOGFORMAT_LIST` is a placeholder in the lift. The closure of `convert_net_data_to_file_data` takes its place.

use crate::log_server::{EventHandle, IoError, LogArchiveWriteContext, write_status};
use crate::wide::{wcslen, wcsncpy};

/// LIFT: the `_filePath` size in wide characters (`MAX_PATH`).
pub const MAX_PATH: usize = 260;

/// LIFT: the size of the file buffer of `ConvertNetDataToFileData` (0xF78 bytes are given to the converter).
const FILE_BUFFER_SIZE: usize = 0xF78;

/// LIFT: the size limit of a log file for the split (`GetFileSize` above this value splits).
const SPLIT_FILE_SIZE: u32 = 0x1F40_0000;

/// LIFT: the Win32 `ERROR_INVALID_HANDLE`.
const ERROR_INVALID_HANDLE: u32 = 6;

/// LIFT: the Win32 `ERROR_IO_INCOMPLETE`.
const ERROR_IO_INCOMPLETE: u32 = 996;

/// LIFT: the UTF-8 signature that `createUnsentFile` writes first.
const UTF8_SIGNATURE: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// LIFT: a file handle that [`LogArchiveIo`] gave. `None` in the file context is `INVALID_HANDLE_VALUE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileHandle(pub u64);

/// PDB: `_SYSTEMTIME`. The local time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemTime {
    /// PDB: `wYear`.
    pub w_year: u16,
    /// PDB: `wMonth`.
    pub w_month: u16,
    /// PDB: `wDayOfWeek`.
    pub w_day_of_week: u16,
    /// PDB: `wDay`.
    pub w_day: u16,
    /// PDB: `wHour`.
    pub w_hour: u16,
    /// PDB: `wMinute`.
    pub w_minute: u16,
    /// PDB: `wSecond`.
    pub w_second: u16,
    /// PDB: `wMilliseconds`.
    pub w_milliseconds: u16,
}

/// LIFT: the Windows calls of the file manager (R5). The host implements it with the real files, the local clock
/// and the events. A test implements it in memory.
pub trait LogArchiveIo {
    /// `GetLocalTime`.
    fn get_local_time(&mut self) -> SystemTime;
    /// `CreateFileW(path, GENERIC_WRITE, FILE_SHARE_READ, .., OPEN_ALWAYS, FILE_FLAG_OVERLAPPED)`. An old file is
    /// kept, not cut.
    ///
    /// # Errors
    /// The Win32 error code of the failed call.
    fn create_file(&mut self, path: &str) -> Result<FileHandle, IoError>;
    /// `WriteFile` at `offset` (`_OVERLAPPED::Offset`), then `GetOverlappedResult`: the bytes that the file
    /// took.
    ///
    /// # Errors
    /// The Win32 error code of the failed call.
    fn write_file(&mut self, file: FileHandle, offset: u64, data: &[u8]) -> Result<u32, IoError>;
    /// `CloseHandle`.
    ///
    /// # Errors
    /// The Win32 error code of the failed call.
    fn close_handle(&mut self, file: FileHandle) -> Result<(), IoError>;
    /// `GetFileSize` (the low 32 bits).
    ///
    /// # Errors
    /// The Win32 error code of the failed call.
    fn get_file_size(&mut self, file: FileHandle) -> Result<u32, IoError>;
    /// `ResetEvent`. A null event does nothing.
    fn reset_event(&mut self, event: Option<EventHandle>);
}

/// LIFT: the `Log::Write` and `AlertSender::Write` pair of a "CRASH" line.
fn crash(text: &str) {
    tracing::error!("{text}");
}

/// LIFT: the `Log::Write(file, line, GetLastError(), text)` form.
fn failed(error: IoError, text: &str) {
    tracing::error!(code = error.0, "{text}");
}

/// LIFT: the log id test `static_cast<unsigned int>(logId - 1) > 1`: the index of the file context, or `None`.
fn slot_of(log_id: i32) -> Option<usize> {
    match log_id {
        1 => Some(1),
        2 => Some(2),
        _ => None,
    }
}

/// PDB: `LogArchiveFileContext`. One log file with its write context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogArchiveFileContext {
    /// PDB: `_logId`.
    pub log_id: i32,
    /// PDB: `_eventHandle`. `None` is the null pointer.
    pub event_handle: Option<EventHandle>,
    /// PDB: `_fileHandle`. `None` is `INVALID_HANDLE_VALUE`.
    pub file_handle: Option<FileHandle>,
    /// PDB: `_fileCreationTime`.
    pub file_creation_time: SystemTime,
    /// PDB: `_pWriteContext`. `None` is the null pointer.
    pub write_context: Option<Box<LogArchiveWriteContext>>,
}

impl LogArchiveFileContext {
    /// LIFT: the constructor of `LogArchiveFileContext(int logId)` is inlined in `LogArchiveFileManager::
    /// LogArchiveFileManager` (GameDaemon 0x6bb4a0). No PDB name.
    pub const fn new(log_id: i32) -> Self {
        Self {
            log_id,
            event_handle: None,
            file_handle: None,
            file_creation_time: SystemTime {
                w_year: 0,
                w_month: 0,
                w_day_of_week: 0,
                w_day: 0,
                w_hour: 0,
                w_minute: 0,
                w_second: 0,
                w_milliseconds: 0,
            },
            write_context: None,
        }
    }

    /// PDB: `LogArchiveFileContext::AllocWriteContext` (GameDaemon 0x6bb310). It makes the write context (file
    /// mode 1) with the event of the file context. It needs an event and no write context.
    pub fn alloc_write_context(&mut self) -> bool {
        if let Some(write_context) = &self.write_context {
            crash(&format!(
                "== CRASH == [log archive], write context already exists, writeContext:{:p}",
                std::ptr::from_ref::<LogArchiveWriteContext>(write_context)
            ));
            return false;
        }
        let Some(event) = self.event_handle else {
            crash("== CRASH == [log archive], invalid event handle, eventHandle:0x0");
            return false;
        };
        // LIFT: the allocation failure branch of the C++ (it writes `ctx->hEvent` through a null pointer) cannot
        // happen in Rust.
        let mut write_context = LogArchiveWriteContext::new(1);
        write_context.event = Some(event);
        self.write_context = Some(Box::new(write_context));
        true
    }

    /// PDB: `LogArchiveFileContext::DeallocWriteContext` (GameDaemon 0x6bb410). It drops the write context. With no
    /// write context it logs and gives `false`.
    pub fn dealloc_write_context(&mut self) -> bool {
        if self.write_context.take().is_some() {
            true
        } else {
            crash("== CRASH == [log archive], invalid write context, writeContext:0x0");
            false
        }
    }

    /// LIFT: the inline code `fileHandle = -1` and the zero of the 8 fields of `_fileCreationTime`.
    fn forget_file(&mut self) {
        self.file_handle = None;
        self.file_creation_time = SystemTime::default();
    }
}

/// PDB: `LogArchiveFileManager`. The 2 log files (index 1 and 2 of `_pFileContexts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogArchiveFileManager {
    /// PDB: `_pFileContexts`. Index 0 is not used. (The C++ leaves it not set. Here it is `None`.)
    pub file_contexts: [Option<LogArchiveFileContext>; 3],
    /// PDB: `_filePath`. The directory of the log files (wide, 0 at the end).
    pub file_path: [u16; MAX_PATH],
    /// PDB: `_serverType`.
    pub server_type: u32,
    /// PDB: `_serverNo`.
    pub server_no: u32,
}

impl Default for LogArchiveFileManager {
    fn default() -> Self {
        Self::new()
    }
}

impl LogArchiveFileManager {
    /// PDB: `LogArchiveFileManager::LogArchiveFileManager` (GameDaemon 0x6bb4a0). The file contexts for log id 1
    /// and 2, an empty path, server type and number 0.
    pub const fn new() -> Self {
        Self {
            file_contexts: [
                None,
                Some(LogArchiveFileContext::new(1)),
                Some(LogArchiveFileContext::new(2)),
            ],
            file_path: [0; MAX_PATH],
            server_type: 0,
            server_no: 0,
        }
    }

    /// PDB: `LogArchiveFileManager::Initialize` (GameDaemon 0x6bb560). It sets the directory, the server type and
    /// the server number. A null path or a number of 0x80000000 or more gives `false` with a log line. A path of
    /// 260 characters or more gives `false` with no line.
    // BUG: the C++ copies `len` characters with `wcsncpy` and no 0. A short path over a longer old one keeps the
    // tail of the old one (`_filePath` is zeroed only by the constructor). Kept (phase 1).
    pub fn initialize(&mut self, path: Option<&[u16]>, server_type: u32, server_no: u32) -> bool {
        let Some(path) =
            path.filter(|_| i32::try_from(server_type).is_ok() && i32::try_from(server_no).is_ok())
        else {
            crash(&format!(
                "== CRASH == [log archive], invalid parameter, pFilePath:{}, serverType:{}, serverNo:{}",
                if path.is_some() { "set" } else { "0x0" },
                server_type,
                server_no
            ));
            return false;
        };
        let len = wcslen(path);
        if len >= 0x104 {
            return false;
        }
        // LIFT: `wcsncpy(_filePath, pFilePath, len)` copies `len` characters. Here `wcsncpy` is the CRT form with
        // the zero fill, so the copy targets the first `len` characters only.
        if let Some(head) = self.file_path.get_mut(..len) {
            wcsncpy(head, &path[..len]);
        }
        self.server_type = server_type;
        self.server_no = server_no;
        true
    }

    /// PDB: `LogArchiveFileManager::CloseAllFiles` (GameDaemon 0x6bb640). It closes the open files, clears the
    /// creation times and drops the write contexts of log id 1 and 2.
    pub fn close_all_files(&mut self, io: &mut impl LogArchiveIo) {
        for context in self.file_contexts.iter_mut().skip(1) {
            let Some(ctx) = context else {
                crash("== CRASH == [log archive], invalid file context, fileContext:0x0");
                continue;
            };
            if let Some(handle) = ctx.file_handle {
                if io.close_handle(handle).is_err() {
                    tracing::error!("[log archive], CloseHandle failed.");
                }
                ctx.forget_file();
            }
            if ctx.write_context.is_some() && !ctx.dealloc_write_context() {
                crash("== CRASH == [log archive], write context deallocation failed");
            }
        }
    }

    /// LIFT: take the file context out of its slot, run `f`, put it back. It lets a method use the context and
    /// `self` at once. A missing context gives `None`.
    fn with_context<R>(
        &mut self,
        slot: usize,
        f: impl FnOnce(&mut Self, &mut LogArchiveFileContext) -> R,
    ) -> Option<R> {
        let mut ctx = self.file_contexts.get_mut(slot)?.take()?;
        let result = f(self, &mut ctx);
        if let Some(place) = self.file_contexts.get_mut(slot) {
            *place = Some(ctx);
        }
        Some(result)
    }

    /// PDB: `LogArchiveFileManager::WriteToFile` (GameDaemon 0x6bb740). It writes the gathering buffer to the
    /// file (it opens the file first, and splits it by size or time), then switches the buffers.
    // BUG(fixed): with no write context the C++ reads `wc->_status` through a null pointer (GameDaemon 0x6bb740,
    // line 150 of the lift). Fix: the log line prints null and the result is `false`. Client sees: same.
    pub fn write_to_file(&self, ctx: &mut LogArchiveFileContext, io: &mut impl LogArchiveIo) -> bool {
        let usable = ctx
            .write_context
            .as_deref()
            .is_some_and(|wc| wc.gathering_buffer().is_some());
        if !usable {
            crash(&format!(
                "== CRASH == [log archive], invalid write context, logId:{}, writeContext:{:p}, writeBuffer:null",
                ctx.log_id,
                ctx.write_context
                    .as_deref()
                    .map_or(std::ptr::null(), std::ptr::from_ref)
            ));
            return false;
        }
        if ctx.file_handle.is_none() && !self.create_unsent_file(ctx, io) {
            tracing::error!("[log archive], createUnsentFile failed");
            return false;
        }
        if self.check_file_split(ctx, io) && !self.split_unsent_file(ctx, io) {
            tracing::error!("[log archive], unsent file split failed, logId:{}", ctx.log_id);
        }
        let Some(wc) = ctx.write_context.as_deref_mut() else {
            return false;
        };
        let offset = wc.offset;
        let data = wc
            .gathering_buffer()
            .map(|buffer| buffer.chunk.clone())
            .unwrap_or_default();
        let result = match ctx.file_handle {
            Some(handle) => io.write_file(handle, offset, &data),
            None => Err(IoError(ERROR_INVALID_HANDLE)),
        };
        match result {
            Ok(written) => {
                if let Some(wc) = ctx.write_context.as_deref_mut() {
                    // LIFT: the overlapped write finishes at once. `GetOverlappedResult` takes the result later.
                    wc.pending = Some(Ok(written));
                    wc.switch_status();
                }
                true
            }
            Err(error) => {
                failed(error, "[log archive], WriteFile error.");
                false
            }
        }
    }

    /// PDB: `LogArchiveFileManager::ConvertNetDataToFileData` (GameDaemon 0x6bb950). It converts each network
    /// record of the 2 buffers of `write_context` to file text, pushes the text to the file of its log type, and
    /// clears the network buffer.
    ///
    /// `convert(log_type, body, out)` is the `LogArchiveUtil::ConvertNetDataToFileData(out, 0xF78, body,
    /// LOGFORMAT_LIST[log_type] + 1)` call: it gives the number of bytes in `out` (0 is a failure). `body` is the
    /// record after its 7 header bytes.
    // ❓ The converter and `LOGFORMAT_LIST` are lift stubs (the table of `LogFormat.obj` is not lifted).
    // LIFT: the C++ takes `LogArchiveWriteContext const *` and changes the buffers through the pointers. The
    // port takes `&mut`.
    pub fn convert_net_data_to_file_data(
        &mut self,
        write_context: &mut LogArchiveWriteContext,
        convert: &mut impl FnMut(u16, &[u8], &mut [u8]) -> u32,
    ) -> bool {
        for index in 0..2 {
            let Some(buffer) = write_context.write_buffers.get(index).and_then(Option::as_ref) else {
                crash("== CRASH == [log archive], invalid writeBuffer, pWriteContext->_pWriteBuffers[i]:0x0");
                return false;
            };
            if buffer.curr_buffer_count == 0 {
                continue;
            }
            let Some(records) = buffer
                .records
                .as_ref()
                .filter(|_| buffer.curr_buffer_chunk_size() != 0)
            else {
                crash(&format!(
                    "== CRASH == [log archive], invalid write buffer, currBufferChunkSize:{}, pWsaBufs:{}",
                    buffer.curr_buffer_chunk_size(),
                    if buffer.records.is_some() { "set" } else { "0x0" }
                ));
                return false;
            };
            let mut file_buffer = [0u8; 3968];
            for record in records
                .iter()
                .take(usize::try_from(buffer.curr_buffer_count).unwrap_or(usize::MAX))
            {
                if record.len() <= 7 {
                    crash(&format!(
                        "== CRASH == [log archive], invalid buffer length, pWsaBufs[j].len:{}",
                        record.len()
                    ));
                    return false;
                }
                if record.get(2) == Some(&5) {
                    continue;
                }
                let log_type = u16::from_le_bytes([record[5], record[6]]);
                let size = convert(log_type, &record[7..], &mut file_buffer[..FILE_BUFFER_SIZE]);
                if size == 0 {
                    crash("== CRASH == [log archive], cannot convert network data, fileBufferSize:0");
                    return false;
                }
                // LIFT: `static_cast<short>(logType)` sign-extends to the `int` log id. The result is not read.
                let log_id = i32::from(i16::from_le_bytes(log_type.to_le_bytes()));
                let size = usize::try_from(size).unwrap_or(usize::MAX).min(FILE_BUFFER_SIZE);
                self.push_write_data(log_id, &file_buffer[..size]);
                file_buffer[..FILE_BUFFER_SIZE].fill(0);
            }
            if let Some(buffer) = write_context
                .write_buffers
                .get_mut(index)
                .and_then(Option::as_mut)
            {
                buffer.clear_network_buffer();
            }
        }
        true
    }

    /// PDB: `LogArchiveFileManager::PushWriteData` (GameDaemon 0x6bbc70). It adds file text to the gathering
    /// buffer of log id 1 or 2. It makes the write context when there is none.
    // LIFT: the C++ takes `pBuffer` and `bufferSize` apart. The slice joins them. A null pointer, a size of 0 and a
    // size of 0x80000000 or more are the invalid parameter branch.
    // BUG(fixed): with no gathering buffer the C++ reads through a null write context for the log line
    // (GameDaemon 0x6bbc70). Fix: the line prints null. Client sees: same (the result is `false`).
    pub fn push_write_data(&mut self, log_id: i32, data: &[u8]) -> bool {
        let Some(slot) = slot_of(log_id).filter(|_| !data.is_empty() && i32::try_from(data.len()).is_ok())
        else {
            crash(&format!(
                "== CRASH == [log archive], invalid parameter, logId:{}, pBuffer:{:p}, bufferSize:{}",
                log_id,
                data.as_ptr(),
                data.len()
            ));
            return false;
        };
        let Some(ctx) = self.file_contexts.get_mut(slot).and_then(Option::as_mut) else {
            crash("== CRASH == [log archive], invalid file context, fileContext:0x0");
            return false;
        };
        if ctx.write_context.is_none() && !ctx.alloc_write_context() {
            crash("== CRASH == [log archive], write context allocation failed");
            return false;
        }
        let Some(buffer) = ctx
            .write_context
            .as_deref_mut()
            .and_then(LogArchiveWriteContext::gathering_buffer_mut)
        else {
            crash(&format!(
                "== CRASH == [log archive], invalid file context, logId:{log_id}, writeContext:set, writeBuffer:0x0"
            ));
            return false;
        };
        buffer.push_file_data(data)
    }

    /// PDB: `LogArchiveFileManager::IsWritting` (GameDaemon 0x6bbea0). It is `true` when a buffer is on its way to
    /// the file (the status is not idle).
    // BUG(fixed): with no file context the C++ reads `ctx->_pWriteContext` through a null pointer for the log line
    // (GameDaemon 0x6bbea0). Fix: the line prints null. Client sees: same (the result is `false`).
    pub fn is_writting(&self, log_id: i32) -> bool {
        let Some(slot) = slot_of(log_id) else {
            crash(&format!(
                "== CRASH == [log archive], invalid parameter, logId:{log_id}"
            ));
            return false;
        };
        let write_context = self
            .file_contexts
            .get(slot)
            .and_then(Option::as_ref)
            .and_then(|ctx| ctx.write_context.as_deref());
        match write_context {
            Some(wc) => wc.status != write_status::IDLE,
            None => {
                crash(&format!(
                    "== CRASH == [log archive], invalid file context, logId:{log_id}, fileContext:{}, writeContext:0x0",
                    if self.file_contexts.get(slot).is_some_and(Option::is_some) {
                        "set"
                    } else {
                        "0x0"
                    }
                ));
                false
            }
        }
    }

    /// PDB: `LogArchiveFileManager::SetEvent` (GameDaemon 0x6bbfb0). It stores the event of log id 1 or 2. A null
    /// event is refused.
    pub fn set_event(&mut self, log_id: i32, event: Option<EventHandle>) -> bool {
        let (Some(slot), Some(event)) = (slot_of(log_id), event) else {
            crash(&format!(
                "== CRASH == [log archive], invalid parameter, logId:{log_id}, eventHandle:{}",
                if event.is_some() { "set" } else { "0x0" }
            ));
            return false;
        };
        let Some(ctx) = self.file_contexts.get_mut(slot).and_then(Option::as_mut) else {
            crash("== CRASH == [log archive], invalid file context, fileContext:0x0");
            return false;
        };
        ctx.event_handle = Some(event);
        true
    }

    /// PDB: `LogArchiveFileManager::GetEvent` (GameDaemon 0x6bc0a0). The event of log id 1 or 2. `None` is the
    /// null result (also for a bad id).
    pub fn get_event(&self, log_id: i32) -> Option<EventHandle> {
        let Some(slot) = slot_of(log_id) else {
            crash(&format!(
                "== CRASH == [log archive], invalid parameter, logId:{log_id}"
            ));
            return None;
        };
        let Some(ctx) = self.file_contexts.get(slot).and_then(Option::as_ref) else {
            crash("== CRASH == [log archive], invalid file context, fileContext:0x0");
            return None;
        };
        ctx.event_handle
    }

    /// PDB: `LogArchiveFileManager::Write` (GameDaemon 0x6bc160). It starts a file write for log id 1 or 2 when
    /// data waits: the status is not idle, or the first buffer holds data. The result is `true` even when
    /// `WriteToFile` fails.
    // BUG(fixed): with no file context or no write context the C++ reads through null pointers for the log line
    // (GameDaemon 0x6bc160). Fix: the line prints null. Client sees: same (the result is `false`).
    pub fn write(&mut self, log_id: i32, io: &mut impl LogArchiveIo) -> bool {
        let Some(slot) = slot_of(log_id) else {
            crash(&format!(
                "== CRASH == [log archive], invalid parameter, logId:{log_id}"
            ));
            return false;
        };
        let usable = self
            .file_contexts
            .get(slot)
            .and_then(Option::as_ref)
            .and_then(|ctx| ctx.write_context.as_deref())
            .filter(|wc| wc.gathering_buffer().is_some())
            .map(|wc| {
                // LIFT: `_pWriteBuffers[0]->_currBufferCount`. A null first buffer counts as 0 (the C++ reads
                // through a null pointer).
                let first = wc
                    .write_buffers
                    .first()
                    .and_then(Option::as_ref)
                    .map_or(0, |b| b.curr_buffer_count);
                wc.status != write_status::IDLE || first != 0
            });
        let Some(start) = usable else {
            crash(&format!(
                "== CRASH == [log archive], invalid file context, logId:{log_id}, fileContext:0x0, writeContext:0x0, writeBuffer:0x0"
            ));
            return false;
        };
        if start {
            self.with_context(slot, |manager, ctx| manager.write_to_file(ctx, io));
        }
        true
    }

    /// LIFT: `GetOverlappedResult(file, wc, &bytes, wait)` in the synchronous model: it takes the result that
    /// `WriteToFile` stored. No stored result is an incomplete overlapped.
    fn overlapped_result(wc: &mut LogArchiveWriteContext) -> Result<u32, IoError> {
        wc.pending.take().unwrap_or(Err(IoError(ERROR_IO_INCOMPLETE)))
    }

    /// LIFT: the step that `WriteComplete` and `waitComplete` share after a good `GetOverlappedResult` with bytes:
    /// it clears the writing buffer, moves the file offset and gives the count of the gathering buffer.
    fn finish_write(wc: &mut LogArchiveWriteContext, written: u32) -> u32 {
        if let Some(buffer) = wc.writing_buffer_mut() {
            buffer.clear_file_buffer();
        }
        wc.offset = wc.offset.wrapping_add(u64::from(written));
        wc.gathering_buffer().map_or(0, |buffer| buffer.curr_buffer_count)
    }

    /// PDB: `LogArchiveFileManager::WriteComplete` (GameDaemon 0x6bc2c0). The host calls it when the write event
    /// is set. It reads the write result, clears the written buffer, then writes the other buffer or goes idle.
    // BUG(fixed): with no file context the C++ reads `ctx->_pWriteContext` through a null pointer for the log line
    // (GameDaemon 0x6bc2c0). Fix: the line prints null. Client sees: same (the result is `false`).
    // LIFT: `GetOverlappedResult` cannot fail with a bad handle in the synchronous model. The branch of
    // line 355 is a result of [`LogArchiveIo::write_file`] that the model takes at `WriteToFile`.
    pub fn write_complete(&mut self, log_id: i32, io: &mut impl LogArchiveIo) -> bool {
        let Some(slot) = slot_of(log_id) else {
            crash(&format!(
                "== CRASH == [log archive], invalid parameter, logId:{log_id}"
            ));
            return false;
        };
        let has_write_context = self
            .file_contexts
            .get(slot)
            .and_then(Option::as_ref)
            .is_some_and(|ctx| ctx.write_context.is_some());
        if !has_write_context {
            crash(&format!(
                "== CRASH == [log archive], invalid file context, fileContext:{}, writeContext:0x0",
                if self.file_contexts.get(slot).is_some_and(Option::is_some) {
                    "set"
                } else {
                    "0x0"
                }
            ));
            return false;
        }
        if !self.is_writting(log_id) {
            crash("== CRASH == [log archive], not writting but receive send complete event");
            return false;
        }
        let Some(wc) = self
            .file_contexts
            .get_mut(slot)
            .and_then(Option::as_mut)
            .and_then(|ctx| ctx.write_context.as_deref_mut())
        else {
            return false;
        };
        match Self::overlapped_result(wc) {
            Err(error) => {
                failed(error, "[log archive], GetOverlappedResult error");
                false
            }
            Ok(0) => {
                tracing::error!("[log archive], write result value is zero, writtenBytes:0");
                false
            }
            Ok(written) => {
                if Self::finish_write(wc, written) != 0 {
                    self.write(log_id, io)
                } else {
                    wc.status = write_status::IDLE;
                    true
                }
            }
        }
    }

    /// PDB: `LogArchiveFileManager::Flush` (GameDaemon 0x6bc4f0). It waits for the write in progress of each log
    /// file, writes the data that is left, waits again, then resets the events.
    pub fn flush(&mut self, io: &mut impl LogArchiveIo) {
        for log_id in 1..3 {
            let Ok(slot) = usize::try_from(log_id) else {
                continue;
            };
            let has_write_context = self
                .file_contexts
                .get(slot)
                .and_then(Option::as_ref)
                .is_some_and(|ctx| ctx.write_context.is_some());
            if !has_write_context {
                continue;
            }
            if self.is_writting(log_id)
                && !self
                    .with_context(slot, |m, ctx| m.wait_complete(ctx))
                    .unwrap_or(false)
            {
                continue;
            }
            if self.is_writting(log_id) {
                self.with_context(slot, |manager, ctx| {
                    manager.write_to_file(ctx, io);
                    manager.wait_complete(ctx);
                });
            }
        }
        for ctx in self.file_contexts.iter().skip(1).flatten() {
            if let Some(wc) = ctx.write_context.as_deref() {
                io.reset_event(wc.event);
            }
        }
    }

    /// PDB: `LogArchiveFileManager::waitComplete` (GameDaemon 0x6bc5b0). It waits for the write in progress of the
    /// file context (`GetOverlappedResult` with wait), then clears the written buffer. The status goes idle when
    /// the other buffer is empty.
    // BUG(fixed): with no file context the C++ reads `pFileContext->_pWriteContext` through a null pointer for
    // the log line (GameDaemon 0x6bc5b0). Fix: a Rust reference is never null, so the branch is only the missing
    // write context. Client sees: same.
    pub fn wait_complete(&self, ctx: &mut LogArchiveFileContext) -> bool {
        let log_id = ctx.log_id;
        let Some(wc) = ctx.write_context.as_deref_mut() else {
            crash("== CRASH == [log archive], invalid file context, fileContext:set, writeContext:0x0");
            return false;
        };
        // LIFT: the C++ calls `GetWritingBuffer` for the test, and 2 more times for the 2 lines of the error.
        if wc.get_writing_buffer().is_some() && wc.gathering_buffer().is_some() {
            // LIFT: the C++ tests `IsWritting(logId)` here. A writing buffer exists only when the status is not
            // idle, so the test is always true.
            return match Self::overlapped_result(wc) {
                Err(error) => {
                    failed(error, "[log archive], GetOverlappedResult error");
                    false
                }
                Ok(0) => {
                    tracing::error!("[log archive], write result value is zero, writtenBytes:0");
                    false
                }
                Ok(written) => {
                    if Self::finish_write(wc, written) == 0 {
                        wc.status = write_status::IDLE;
                    }
                    true
                }
            };
        }
        for _ in 0..2 {
            let writing = wc.get_writing_buffer();
            crash(&format!(
                "== CRASH == [log archive], invalid write context, logId:{log_id}, writing writeBuffer:{writing:?}, gathering writeBuffer:{}",
                if wc.gathering_buffer().is_some() {
                    "set"
                } else {
                    "0x0"
                }
            ));
        }
        false
    }

    /// PDB: `LogArchiveFileManager::createUnsentFile` (GameDaemon 0x6bc7d0). It opens a new file
    /// `<path>\TT-NN-LL-YYYY-MM-DD-HH-MM-SS-000.unsent` (server type, server number, log id, local time), writes
    /// the UTF-8 signature, closes the old file and makes the new one the file of the context.
    // LIFT: the C++ writes the file name with `swprintf_s` into 260 wide characters. A name of 260 or more is
    // an invalid parameter (the CRT handler ends the process). The port logs and gives `false`.
    // LIFT: the C++ reads the result of the signature write with `GetOverlappedResult` (line 484). The
    // synchronous [`LogArchiveIo::write_file`] has both results in one call. The line 479 branch has them.
    // ❓ The path separator is the literal backslash of the C++ string. The host `LogArchiveIo` maps it.
    pub fn create_unsent_file(&self, ctx: &mut LogArchiveFileContext, io: &mut impl LogArchiveIo) -> bool {
        if ctx.write_context.is_none() {
            crash(&format!(
                "== CRASH == [log archive], invalid file context, _filePath:set, logId:{}, fileContext:set, writeContext:0x0",
                ctx.log_id
            ));
            return false;
        }
        let now = io.get_local_time();
        let directory = String::from_utf16_lossy(&self.file_path[..wcslen(&self.file_path)]);
        let name = format!(
            "{}\\{:02}-{:02}-{:02}-{:04}-{:02}-{:02}-{:02}-{:02}-{:02}-000.unsent",
            directory,
            self.server_type,
            self.server_no,
            ctx.log_id,
            now.w_year,
            now.w_month,
            now.w_day,
            now.w_hour,
            now.w_minute,
            now.w_second
        );
        if name.encode_utf16().count() >= MAX_PATH {
            crash("== CRASH == [log archive], file name too long");
            return false;
        }
        let handle = match io.create_file(&name) {
            Ok(handle) => handle,
            Err(error) => {
                failed(error, "[log archive], CreateFile error");
                return false;
            }
        };
        match io.write_file(handle, 0, &UTF8_SIGNATURE) {
            Ok(_) => {
                if ctx.file_handle.is_none() || Self::close_unsent_file(ctx, io) {
                    if let Some(wc) = ctx.write_context.as_deref_mut() {
                        wc.offset = wc.offset.wrapping_add(3);
                    }
                    ctx.file_handle = Some(handle);
                    ctx.file_creation_time = now;
                    return true;
                }
                tracing::error!("[log archive], closeUnsentFile failed");
            }
            Err(error) => failed(error, "[log archive], WriteFile error"),
        }
        if let Err(error) = io.close_handle(handle) {
            failed(error, "[log archive], CloseHandle error");
        }
        false
    }

    /// PDB: `LogArchiveFileManager::closeUnsentFile` (GameDaemon 0x6bcb20). It closes the file of the context,
    /// clears the creation time and the write offset.
    // BUG(fixed): with no write context the C++ reads `pFileContext->_pWriteContext` for the log line (a null
    // `pFileContext` crashes there; GameDaemon 0x6bcb20). Fix: a Rust reference is never null. Client sees: same.
    // LIFT: the method does not use `this`. The port is an associated function.
    pub fn close_unsent_file(ctx: &mut LogArchiveFileContext, io: &mut impl LogArchiveIo) -> bool {
        if ctx.write_context.is_none() {
            crash("== CRASH == [log archive], invalid parameter, fileContext:set, writeContext:0x0");
            return false;
        }
        let Some(handle) = ctx.file_handle else {
            crash("== CRASH == [log archive], invalid file handle, fileHandle:0xffffffffffffffff");
            return false;
        };
        match io.close_handle(handle) {
            Ok(()) => {
                ctx.forget_file();
                if let Some(wc) = ctx.write_context.as_deref_mut() {
                    wc.offset = 0;
                }
                true
            }
            Err(error) => {
                failed(error, "[log archive], CloseHandle error");
                false
            }
        }
    }

    /// PDB: `LogArchiveFileManager::checkFileSplit` (GameDaemon 0x6bcc40). A file splits by size or by time.
    pub fn check_file_split(&self, ctx: &LogArchiveFileContext, io: &mut impl LogArchiveIo) -> bool {
        self.check_file_split_by_size(ctx, io) || self.check_file_split_by_time(ctx, io)
    }

    /// PDB: `LogArchiveFileManager::splitUnsentFile` (GameDaemon 0x6bccc0). A split makes the next file.
    pub fn split_unsent_file(&self, ctx: &mut LogArchiveFileContext, io: &mut impl LogArchiveIo) -> bool {
        if self.create_unsent_file(ctx, io) {
            true
        } else {
            tracing::error!("[log archive], createUnsentFile failed");
            false
        }
    }

    /// PDB: `LogArchiveFileManager::checkFileSplitBySize` (GameDaemon 0x6bcd40). `true` when the file is over
    /// 0x1F400000 bytes (500 MiB). A `GetFileSize` error gives `false`.
    // ❓ `GetFileSize` gives the low 32 bits. A file of 4 GiB or more reads as a small size (the C++ ignores the
    // high part).
    // LIFT: the method does not use `this`; the port keeps the receiver for the call shape.
    pub fn check_file_split_by_size(&self, ctx: &LogArchiveFileContext, io: &mut impl LogArchiveIo) -> bool {
        let size = match ctx.file_handle {
            Some(handle) => io.get_file_size(handle),
            None => Err(IoError(ERROR_INVALID_HANDLE)),
        };
        match size {
            Ok(size) => size > SPLIT_FILE_SIZE,
            Err(error) => {
                failed(error, "[log archive], cannot retrieve file size");
                false
            }
        }
    }

    /// PDB: `LogArchiveFileManager::checkFileSplitByTime` (GameDaemon 0x6bcdd0). `true` when the local time is
    /// later than the creation time in the year, the month, the day or the hour (each one alone), or when the
    /// minute is more than 10 above.
    // ❓ Each field is compared alone, in the order year, month, day, hour, minute. No test checks that the
    // larger fields are equal. Thus a file made at 10:59 splits at 11:00 (the hour test has no minute guard). The
    // port keeps the order and the tests (phase 1).
    // LIFT: the method does not use `this`; the port keeps the receiver for the call shape.
    pub fn check_file_split_by_time(&self, ctx: &LogArchiveFileContext, io: &mut impl LogArchiveIo) -> bool {
        let created = ctx.file_creation_time;
        let now = io.get_local_time();
        // LIFT: `static_cast<short>(wMinute - wMinute)`: the 16-bit difference as a signed number.
        let minutes = i16::from_ne_bytes(now.w_minute.wrapping_sub(created.w_minute).to_ne_bytes());
        now.w_year > created.w_year
            || now.w_month > created.w_month
            || now.w_day > created.w_day
            || now.w_hour > created.w_hour
            || minutes > 10
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log_server::LogArchiveWriteBuffer;
    use crate::wide::utf16;

    /// An in-memory file system with a clock.
    #[derive(Default)]
    struct MemIo {
        now: SystemTime,
        /// (name, bytes, open)
        files: Vec<(String, Vec<u8>, bool)>,
        fail_create: Option<u32>,
        fail_write: Option<u32>,
        fail_close: Option<u32>,
        size: Option<Result<u32, IoError>>,
        reset: Vec<Option<EventHandle>>,
    }

    impl LogArchiveIo for MemIo {
        fn get_local_time(&mut self) -> SystemTime {
            self.now
        }
        fn create_file(&mut self, path: &str) -> Result<FileHandle, IoError> {
            if let Some(code) = self.fail_create {
                return Err(IoError(code));
            }
            if let Some(i) = self.files.iter().position(|f| f.0 == path) {
                self.files[i].2 = true;
                return Ok(FileHandle(u64::try_from(i).unwrap()));
            }
            self.files.push((path.to_owned(), Vec::new(), true));
            Ok(FileHandle(u64::try_from(self.files.len() - 1).unwrap()))
        }
        fn write_file(&mut self, file: FileHandle, offset: u64, data: &[u8]) -> Result<u32, IoError> {
            if let Some(code) = self.fail_write {
                return Err(IoError(code));
            }
            let f = &mut self.files[usize::try_from(file.0).unwrap()];
            let start = usize::try_from(offset).unwrap();
            if f.1.len() < start + data.len() {
                f.1.resize(start + data.len(), 0);
            }
            f.1[start..start + data.len()].copy_from_slice(data);
            Ok(u32::try_from(data.len()).unwrap())
        }
        fn close_handle(&mut self, file: FileHandle) -> Result<(), IoError> {
            if let Some(code) = self.fail_close {
                return Err(IoError(code));
            }
            self.files[usize::try_from(file.0).unwrap()].2 = false;
            Ok(())
        }
        fn get_file_size(&mut self, file: FileHandle) -> Result<u32, IoError> {
            self.size.unwrap_or_else(|| {
                Ok(u32::try_from(self.files[usize::try_from(file.0).unwrap()].1.len()).unwrap())
            })
        }
        fn reset_event(&mut self, event: Option<EventHandle>) {
            self.reset.push(event);
        }
    }

    fn time(minute: u16, second: u16) -> SystemTime {
        SystemTime {
            w_year: 2019,
            w_month: 3,
            w_day_of_week: 5,
            w_day: 1,
            w_hour: 10,
            w_minute: minute,
            w_second: second,
            w_milliseconds: 0,
        }
    }

    fn manager() -> LogArchiveFileManager {
        let mut m = LogArchiveFileManager::new();
        assert!(m.initialize(Some(&utf16("D:\\log")), 3, 7));
        assert!(m.set_event(1, Some(EventHandle(11))));
        assert!(m.set_event(2, Some(EventHandle(12))));
        m
    }

    const NAME_1: &str = "D:\\log\\03-07-01-2019-03-01-10-00-05-000.unsent";

    #[test]
    fn constructor_makes_contexts_for_log_id_1_and_2() {
        let m = LogArchiveFileManager::new();
        assert!(m.file_contexts[0].is_none());
        for id in 1..3 {
            let ctx = m.file_contexts[id].as_ref().unwrap();
            assert_eq!(ctx.log_id, i32::try_from(id).unwrap());
            assert_eq!(
                (ctx.event_handle, ctx.file_handle, ctx.write_context.is_none()),
                (None, None, true)
            );
        }
        assert_eq!((m.file_path, m.server_type, m.server_no), ([0; MAX_PATH], 0, 0));
    }

    #[test]
    fn initialize_checks_the_parameters() {
        let mut m = LogArchiveFileManager::new();
        assert!(!m.initialize(None, 1, 1));
        assert!(!m.initialize(Some(&utf16("a")), 0x8000_0000, 1));
        assert!(!m.initialize(Some(&utf16("a")), 1, 0x8000_0000));
        assert!(!m.initialize(Some(&vec![u16::from(b'a'); 0x104]), 1, 1));
        assert_eq!((m.file_path[0], m.server_type), (0, 0));
        assert!(m.initialize(Some(&vec![u16::from(b'a'); 0x103]), 4, 5));
        assert_eq!(
            (m.file_path[0x102], m.file_path[0x103], m.server_type, m.server_no),
            (97, 0, 4, 5)
        );
    }

    #[test]
    fn initialize_keeps_the_tail_of_the_old_path() {
        // BUG (kept): the C++ copies `len` characters and no 0.
        let mut m = LogArchiveFileManager::new();
        assert!(m.initialize(Some(&utf16("abcdef")), 1, 1));
        assert!(m.initialize(Some(&utf16("xy")), 1, 1));
        assert_eq!(String::from_utf16_lossy(&m.file_path[..7]), "xycdef\0");
    }

    #[test]
    fn alloc_and_dealloc_write_context() {
        let mut ctx = LogArchiveFileContext::new(1);
        assert!(!ctx.alloc_write_context(), "no event");
        assert!(!ctx.dealloc_write_context(), "no write context");
        ctx.event_handle = Some(EventHandle(5));
        assert!(ctx.alloc_write_context());
        let wc = ctx.write_context.as_deref().unwrap();
        assert_eq!(
            (wc.status, wc.mode, wc.event, wc.offset),
            (write_status::IDLE, 1, Some(EventHandle(5)), 0)
        );
        assert!(
            wc.write_buffers
                .iter()
                .flatten()
                .all(|b| b.mode == 1 && b.records.is_none())
        );
        assert!(!ctx.alloc_write_context(), "already there");
        assert!(ctx.dealloc_write_context());
        assert!(ctx.write_context.is_none());
        assert!(!ctx.dealloc_write_context());
    }

    #[test]
    fn write_buffer_constructor_values() {
        let b = LogArchiveWriteBuffer::new(0);
        assert_eq!(
            (
                b.mode,
                b.max_buffer_chunk_size,
                b.max_buffer_count,
                b.curr_buffer_count
            ),
            (0, 0x10000, 0x10, 0)
        );
        assert_eq!((b.curr_buffer_chunk_size(), b.records.is_some()), (0, true));
        assert!(LogArchiveWriteBuffer::new(1).records.is_none());
    }

    #[test]
    fn event_and_id_checks() {
        let mut m = LogArchiveFileManager::new();
        for id in [0, 3, -1] {
            assert!(!m.set_event(id, Some(EventHandle(1))));
            assert_eq!(m.get_event(id), None);
            assert!(!m.is_writting(id));
            assert!(!m.push_write_data(id, b"x"));
            assert!(!m.write(id, &mut MemIo::default()));
            assert!(!m.write_complete(id, &mut MemIo::default()));
        }
        assert!(!m.set_event(1, None));
        assert_eq!(m.get_event(1), None);
        assert!(m.set_event(2, Some(EventHandle(9))));
        assert_eq!(m.get_event(2), Some(EventHandle(9)));
        m.file_contexts[2] = None;
        assert!(!m.set_event(2, Some(EventHandle(9))));
        assert_eq!(m.get_event(2), None);
        assert!(!m.is_writting(2));
    }

    #[test]
    fn push_write_data_checks_and_gathers() {
        let mut m = manager();
        assert!(!m.push_write_data(1, b""));
        assert!(m.file_contexts[1].as_ref().unwrap().write_context.is_none());
        assert!(m.push_write_data(1, b"abc"));
        assert!(!m.is_writting(1), "status idle");
        let wc = m.file_contexts[1]
            .as_ref()
            .unwrap()
            .write_context
            .as_deref()
            .unwrap();
        // The status 2 gathers in buffer 0.
        assert_eq!(wc.write_buffers[0].as_ref().unwrap().chunk, b"abc");
        assert!(wc.write_buffers[1].as_ref().unwrap().chunk.is_empty());
        // No event: the write context cannot be made.
        let mut bare = LogArchiveFileManager::new();
        assert!(!bare.push_write_data(1, b"abc"));
        // A null gathering buffer.
        let ctx = m.file_contexts[2].as_mut().unwrap();
        assert!(ctx.alloc_write_context());
        ctx.write_context.as_deref_mut().unwrap().write_buffers[0] = None;
        assert!(!m.push_write_data(2, b"x"));
    }

    #[test]
    fn write_runs_the_double_buffer_cycle_and_writes_the_file_bytes() {
        let mut m = manager();
        let mut io = MemIo {
            now: time(0, 5),
            ..MemIo::default()
        };
        assert!(m.push_write_data(1, b"hello\n"));
        assert!(m.write(1, &mut io));
        assert_eq!(io.files.len(), 1);
        assert_eq!(io.files[0].0, NAME_1);
        assert_eq!(io.files[0].1, [&UTF8_SIGNATURE[..], b"hello\n"].concat());
        {
            let wc = m.file_contexts[1]
                .as_ref()
                .unwrap()
                .write_context
                .as_deref()
                .unwrap();
            assert_eq!((wc.status, wc.offset), (write_status::WRITE_0, 3));
        }
        assert!(m.is_writting(1));
        // The data now gathers in buffer 1.
        assert!(m.push_write_data(1, b"world\n"));
        assert!(m.write_complete(1, &mut io), "writes the second buffer");
        {
            let wc = m.file_contexts[1]
                .as_ref()
                .unwrap()
                .write_context
                .as_deref()
                .unwrap();
            assert_eq!((wc.status, wc.offset), (write_status::WRITE_1, 9));
            assert!(wc.write_buffers[0].as_ref().unwrap().chunk.is_empty());
        }
        assert!(m.write_complete(1, &mut io));
        let wc = m.file_contexts[1]
            .as_ref()
            .unwrap()
            .write_context
            .as_deref()
            .unwrap();
        assert_eq!((wc.status, wc.offset), (write_status::IDLE, 15));
        assert_eq!(
            io.files[0].1,
            [&UTF8_SIGNATURE[..], b"hello\n", b"world\n"].concat()
        );
        assert!(!m.is_writting(1));
        assert!(!m.write_complete(1, &mut io), "no write in progress");
    }

    #[test]
    fn write_with_nothing_to_write_does_nothing() {
        let mut m = manager();
        let mut io = MemIo::default();
        assert!(!m.write(1, &mut io), "no write context");
        assert!(m.push_write_data(1, b"x"));
        let ctx = m.file_contexts[1].as_mut().unwrap();
        ctx.write_context.as_deref_mut().unwrap().write_buffers[0]
            .as_mut()
            .unwrap()
            .clear_file_buffer();
        assert!(m.write(1, &mut io), "idle and empty: true, no file");
        assert!(io.files.is_empty());
    }

    #[test]
    fn write_complete_refuses_a_zero_result_and_a_missing_result() {
        let mut m = manager();
        let mut io = MemIo {
            now: time(0, 5),
            ..MemIo::default()
        };
        assert!(!m.write_complete(1, &mut io), "no write context");
        assert!(m.push_write_data(1, b"x"));
        assert!(m.write(1, &mut io));
        let wc = m.file_contexts[1]
            .as_mut()
            .unwrap()
            .write_context
            .as_deref_mut()
            .unwrap();
        wc.pending = Some(Ok(0));
        assert!(!m.write_complete(1, &mut io));
        let wc = m.file_contexts[1]
            .as_mut()
            .unwrap()
            .write_context
            .as_deref_mut()
            .unwrap();
        assert_eq!(wc.pending, None);
        assert!(!m.write_complete(1, &mut io), "no stored result");
        let wc = m.file_contexts[1]
            .as_mut()
            .unwrap()
            .write_context
            .as_deref_mut()
            .unwrap();
        wc.pending = Some(Err(IoError(995)));
        assert!(!m.write_complete(1, &mut io));
        assert_eq!(
            m.file_contexts[1]
                .as_ref()
                .unwrap()
                .write_context
                .as_deref()
                .unwrap()
                .status,
            write_status::WRITE_0
        );
    }

    #[test]
    fn write_errors_keep_the_state() {
        let mut m = manager();
        let mut io = MemIo {
            now: time(0, 5),
            fail_create: Some(5),
            ..MemIo::default()
        };
        assert!(m.push_write_data(1, b"x"));
        assert!(m.write(1, &mut io), "Write gives true");
        assert!(m.file_contexts[1].as_ref().unwrap().file_handle.is_none());
        let status = |m: &LogArchiveFileManager| {
            m.file_contexts[1]
                .as_ref()
                .unwrap()
                .write_context
                .as_deref()
                .unwrap()
                .status
        };
        assert_eq!(status(&m), write_status::IDLE);
        io.fail_create = None;
        // The signature write fails: the new file closes.
        io.fail_write = Some(1450);
        let mut ctx = m.file_contexts[1].take().unwrap();
        assert!(!m.write_to_file(&mut ctx, &mut io));
        assert!(ctx.file_handle.is_none());
        assert!(!io.files[0].2, "closed");
        io.fail_write = None;
        assert!(m.write_to_file(&mut ctx, &mut io));
        // The data write fails.
        let handle = ctx.file_handle;
        io.fail_write = Some(1450);
        ctx.write_context.as_deref_mut().unwrap().status = write_status::IDLE;
        assert!(!m.write_to_file(&mut ctx, &mut io));
        assert_eq!(ctx.file_handle, handle);
        assert_eq!(ctx.write_context.as_deref().unwrap().status, write_status::IDLE);
    }

    #[test]
    fn write_to_file_with_a_null_buffer_gives_false() {
        let m = manager();
        let mut ctx = LogArchiveFileContext::new(1);
        assert!(!m.write_to_file(&mut ctx, &mut MemIo::default()));
        ctx.event_handle = Some(EventHandle(1));
        assert!(ctx.alloc_write_context());
        ctx.write_context.as_deref_mut().unwrap().write_buffers[0] = None;
        assert!(!m.write_to_file(&mut ctx, &mut MemIo::default()));
    }

    #[test]
    fn split_by_size_opens_a_new_file() {
        let mut m = manager();
        let mut io = MemIo {
            now: time(0, 5),
            ..MemIo::default()
        };
        assert!(m.push_write_data(1, b"a\n"));
        assert!(m.write(1, &mut io));
        assert!(m.write_complete(1, &mut io));
        // The file is over 0x1F400000 bytes.
        io.size = Some(Ok(SPLIT_FILE_SIZE + 1));
        io.now = time(0, 6);
        assert!(m.push_write_data(1, b"b\n"));
        assert!(m.write(1, &mut io));
        assert_eq!(io.files.len(), 2);
        assert_eq!(io.files[1].0, "D:\\log\\03-07-01-2019-03-01-10-00-06-000.unsent");
        assert!(!io.files[0].2, "old file closed");
        assert_eq!(io.files[1].1, [&UTF8_SIGNATURE[..], b"b\n"].concat());
        let ctx = m.file_contexts[1].as_ref().unwrap();
        assert_eq!(ctx.file_handle, Some(FileHandle(1)));
        assert_eq!(ctx.file_creation_time, time(0, 6));
        assert_eq!(
            ctx.write_context.as_deref().unwrap().offset,
            3,
            "offset restarts after the signature"
        );
        assert!(m.write_complete(1, &mut io));
        assert_eq!(
            m.file_contexts[1]
                .as_ref()
                .unwrap()
                .write_context
                .as_deref()
                .unwrap()
                .offset,
            5
        );
    }

    #[test]
    fn check_file_split_by_size_values() {
        let m = manager();
        let mut ctx = LogArchiveFileContext::new(1);
        let mut io = MemIo::default();
        assert!(!m.check_file_split_by_size(&ctx, &mut io), "no handle");
        ctx.file_handle = Some(FileHandle(0));
        io.files.push((String::new(), Vec::new(), true));
        io.size = Some(Ok(SPLIT_FILE_SIZE));
        assert!(!m.check_file_split_by_size(&ctx, &mut io));
        io.size = Some(Ok(SPLIT_FILE_SIZE + 1));
        assert!(m.check_file_split_by_size(&ctx, &mut io));
        io.size = Some(Err(IoError(6)));
        assert!(!m.check_file_split_by_size(&ctx, &mut io));
    }

    #[test]
    fn check_file_split_by_time_values() {
        let m = manager();
        let mut ctx = LogArchiveFileContext::new(1);
        ctx.file_creation_time = time(5, 0);
        let check = |now: SystemTime| {
            let mut io = MemIo {
                now,
                ..MemIo::default()
            };
            m.check_file_split_by_time(&ctx, &mut io)
        };
        assert!(!check(time(5, 0)));
        assert!(!check(time(15, 0)), "10 minutes: not over");
        assert!(check(time(16, 0)));
        assert!(!check(time(0, 0)), "minute below: negative difference");
        assert!(check(SystemTime {
            w_hour: 11,
            ..time(5, 0)
        }));
        assert!(check(SystemTime {
            w_day: 2,
            ..time(5, 0)
        }));
        assert!(check(SystemTime {
            w_month: 4,
            w_day: 1,
            ..time(5, 0)
        }));
        assert!(check(SystemTime {
            w_year: 2020,
            ..time(5, 0)
        }));
        // A cleared creation time always splits.
        ctx.file_creation_time = SystemTime::default();
        assert!(m.check_file_split_by_time(
            &ctx,
            &mut MemIo {
                now: time(0, 0),
                ..MemIo::default()
            }
        ));
    }

    #[test]
    fn create_unsent_file_names_and_errors() {
        let m = manager();
        let mut io = MemIo {
            now: SystemTime {
                w_year: 2019,
                w_month: 12,
                w_day: 25,
                w_hour: 8,
                w_minute: 9,
                w_second: 1,
                ..SystemTime::default()
            },
            ..MemIo::default()
        };
        let mut ctx = LogArchiveFileContext::new(2);
        assert!(!m.create_unsent_file(&mut ctx, &mut io), "no write context");
        ctx.event_handle = Some(EventHandle(1));
        assert!(ctx.alloc_write_context());
        io.fail_create = Some(3);
        assert!(!m.create_unsent_file(&mut ctx, &mut io));
        io.fail_create = None;
        assert!(m.create_unsent_file(&mut ctx, &mut io));
        assert_eq!(io.files[0].0, "D:\\log\\03-07-02-2019-12-25-08-09-01-000.unsent");
        assert_eq!(ctx.write_context.as_deref().unwrap().offset, 3);
        // The old file does not close: the new file closes and the context keeps its file.
        io.fail_close = Some(5);
        io.now.w_second = 2;
        assert!(!m.create_unsent_file(&mut ctx, &mut io));
        assert_eq!(ctx.file_handle, Some(FileHandle(0)));
        assert_eq!(ctx.write_context.as_deref().unwrap().offset, 3);
        // A file name of 260 characters or more.
        let mut long = manager();
        long.file_path = [u16::from(b'a'); MAX_PATH];
        long.file_path[250] = 0;
        let mut fresh = LogArchiveFileContext::new(1);
        fresh.event_handle = Some(EventHandle(1));
        assert!(fresh.alloc_write_context());
        assert!(!long.create_unsent_file(&mut fresh, &mut MemIo::default()));
    }

    #[test]
    fn close_unsent_file_branches() {
        let mut io = MemIo::default();
        let mut ctx = LogArchiveFileContext::new(1);
        assert!(
            !LogArchiveFileManager::close_unsent_file(&mut ctx, &mut io),
            "no write context"
        );
        ctx.event_handle = Some(EventHandle(1));
        assert!(ctx.alloc_write_context());
        assert!(
            !LogArchiveFileManager::close_unsent_file(&mut ctx, &mut io),
            "no file"
        );
        io.files.push((String::new(), Vec::new(), true));
        ctx.file_handle = Some(FileHandle(0));
        ctx.file_creation_time = time(1, 1);
        ctx.write_context.as_deref_mut().unwrap().offset = 77;
        io.fail_close = Some(6);
        assert!(!LogArchiveFileManager::close_unsent_file(&mut ctx, &mut io));
        assert_eq!(ctx.file_handle, Some(FileHandle(0)));
        io.fail_close = None;
        assert!(LogArchiveFileManager::close_unsent_file(&mut ctx, &mut io));
        assert_eq!(
            (ctx.file_handle, ctx.file_creation_time),
            (None, SystemTime::default())
        );
        assert_eq!(ctx.write_context.as_deref().unwrap().offset, 0);
    }

    #[test]
    fn flush_waits_for_the_write_and_writes_the_other_buffer() {
        let mut m = manager();
        let mut io = MemIo {
            now: time(0, 5),
            ..MemIo::default()
        };
        assert!(m.push_write_data(1, b"one\n"));
        assert!(m.write(1, &mut io));
        assert!(m.push_write_data(1, b"two\n"));
        // An idle file is not written by Flush: it waits for the write in progress only.
        assert!(m.push_write_data(2, b"x"));
        m.flush(&mut io);
        assert_eq!(io.files.len(), 1);
        assert_eq!(io.files[0].1, [&UTF8_SIGNATURE[..], b"one\n", b"two\n"].concat());
        assert!(!m.is_writting(1), "flush waits for the end");
        assert!(!m.is_writting(2));
        assert_eq!(io.reset, [Some(EventHandle(11)), Some(EventHandle(12))]);
    }

    #[test]
    fn flush_with_no_write_context_only_skips() {
        let mut m = manager();
        let mut io = MemIo::default();
        m.flush(&mut io);
        assert!(io.reset.is_empty());
    }

    #[test]
    fn wait_complete_branches() {
        let m = manager();
        let mut ctx = LogArchiveFileContext::new(1);
        assert!(!m.wait_complete(&mut ctx), "no write context");
        ctx.event_handle = Some(EventHandle(1));
        assert!(ctx.alloc_write_context());
        assert!(!m.wait_complete(&mut ctx), "idle: no writing buffer");
        ctx.write_context.as_deref_mut().unwrap().status = write_status::WRITE_0;
        assert!(!m.wait_complete(&mut ctx), "no stored result");
        ctx.write_context.as_deref_mut().unwrap().pending = Some(Ok(0));
        assert!(!m.wait_complete(&mut ctx));
        ctx.write_context.as_deref_mut().unwrap().pending = Some(Ok(4));
        assert!(m.wait_complete(&mut ctx));
        let wc = ctx.write_context.as_deref().unwrap();
        assert_eq!((wc.status, wc.offset), (write_status::IDLE, 4));
    }

    #[test]
    fn close_all_files_closes_and_drops() {
        let mut m = manager();
        let mut io = MemIo {
            now: time(0, 5),
            ..MemIo::default()
        };
        assert!(m.push_write_data(1, b"x"));
        assert!(m.write(1, &mut io));
        m.file_contexts[2] = None;
        m.close_all_files(&mut io);
        let ctx = m.file_contexts[1].as_ref().unwrap();
        assert_eq!(
            (
                ctx.file_handle,
                ctx.file_creation_time,
                ctx.write_context.is_none()
            ),
            (None, SystemTime::default(), true)
        );
        assert!(!io.files[0].2);
        // A CloseHandle error still forgets the file.
        let mut m = manager();
        assert!(m.push_write_data(1, b"x"));
        let mut io = MemIo {
            now: time(0, 5),
            ..MemIo::default()
        };
        assert!(m.write(1, &mut io));
        io.fail_close = Some(6);
        m.close_all_files(&mut io);
        assert!(m.file_contexts[1].as_ref().unwrap().file_handle.is_none());
    }

    /// A network record: `[size 2][cmd][2 bytes][log type 2][body]`.
    fn record(cmd: u8, log_type: u16, body: &[u8]) -> Vec<u8> {
        let mut r = vec![0, 0, cmd, 0, 0];
        r.extend_from_slice(&log_type.to_le_bytes());
        r.extend_from_slice(body);
        r
    }

    fn echo(_: u16, body: &[u8], out: &mut [u8]) -> u32 {
        out[..body.len()].copy_from_slice(body);
        u32::try_from(body.len()).unwrap()
    }

    #[test]
    fn convert_net_data_pushes_each_record_to_its_log_file() {
        let mut m = manager();
        let mut net = LogArchiveWriteContext::new(0);
        for r in [
            record(1, 1, b"A\n"),
            record(5, 1, b"skipped"),
            record(1, 2, b"B\n"),
            record(1, 9, b"C\n"),
        ] {
            assert!(net.write_buffers[1].as_mut().unwrap().push_network_data(&r));
        }
        assert!(m.convert_net_data_to_file_data(&mut net, &mut echo));
        let chunk = |m: &LogArchiveFileManager, i: usize| {
            m.file_contexts[i]
                .as_ref()
                .unwrap()
                .write_context
                .as_deref()
                .unwrap()
                .write_buffers[0]
                .as_ref()
                .unwrap()
                .chunk
                .clone()
        };
        assert_eq!(chunk(&m, 1), b"A\n");
        assert_eq!(chunk(&m, 2), b"B\n");
        let b = net.write_buffers[1].as_ref().unwrap();
        assert_eq!(
            (
                b.curr_buffer_count,
                b.chunk.len(),
                b.records.as_ref().unwrap().len()
            ),
            (0, 0, 0)
        );
    }

    #[test]
    fn convert_net_data_checks_its_input() {
        let mut m = manager();
        let mut net = LogArchiveWriteContext::new(0);
        assert!(
            net.write_buffers[0]
                .as_mut()
                .unwrap()
                .push_network_data(&record(1, 1, b""))
        );
        assert!(
            !m.convert_net_data_to_file_data(&mut net, &mut echo),
            "a record of 7 bytes"
        );
        let mut net = LogArchiveWriteContext::new(0);
        net.write_buffers[1] = None;
        assert!(
            !m.convert_net_data_to_file_data(&mut net, &mut echo),
            "a null buffer"
        );
        // A file mode buffer has no WSABUF list.
        let mut file = LogArchiveWriteContext::new(1);
        assert!(file.write_buffers[0].as_mut().unwrap().push_file_data(b"x"));
        assert!(!m.convert_net_data_to_file_data(&mut file, &mut echo));
        // An empty context is good.
        assert!(m.convert_net_data_to_file_data(&mut LogArchiveWriteContext::new(0), &mut echo));
        // The converter gives 0 for one record.
        let mut net = LogArchiveWriteContext::new(0);
        assert!(
            net.write_buffers[0]
                .as_mut()
                .unwrap()
                .push_network_data(&record(1, 1, b"A"))
        );
        assert!(!m.convert_net_data_to_file_data(&mut net, &mut |_, _, _| 0));
        // A big result is cut to the buffer size.
        let mut net = LogArchiveWriteContext::new(0);
        assert!(
            net.write_buffers[0]
                .as_mut()
                .unwrap()
                .push_network_data(&record(1, 2, b"A"))
        );
        assert!(m.convert_net_data_to_file_data(&mut net, &mut |_, _, out| {
            out.fill(b'z');
            u32::MAX
        }));
        let size = m.file_contexts[2]
            .as_ref()
            .unwrap()
            .write_context
            .as_deref()
            .unwrap()
            .write_buffers[0]
            .as_ref()
            .unwrap()
            .chunk
            .len();
        assert_eq!(size, FILE_BUFFER_SIZE);
    }

    #[test]
    fn write_buffer_push_and_clear_rules() {
        let mut net = LogArchiveWriteBuffer::new(0);
        assert!(!net.push_network_data(b"12345"), "under 6 bytes");
        assert!(!net.push_network_data(&vec![0; 0x2001]), "over 0x2000 bytes");
        assert!(net.push_network_data(&[0; 6]));
        assert!(net.push_network_data(&vec![0; 0x2000]));
        assert!(!net.push_file_data(b"x"), "network buffer");
        assert!(!net.clear_file_buffer());
        assert_eq!(
            (net.curr_buffer_count, net.curr_buffer_chunk_size()),
            (2, 6 + 0x2000)
        );
        assert!(net.clear_network_buffer());
        assert_eq!((net.curr_buffer_count, net.curr_buffer_chunk_size()), (0, 0));
        let mut file = LogArchiveWriteBuffer::new(1);
        assert!(!file.push_file_data(b""));
        assert!(!file.push_network_data(&[0; 6]));
        assert!(!file.clear_network_buffer());
        for _ in 0..20 {
            assert!(file.push_file_data(&vec![1; 0x1000]));
        }
        assert_eq!(
            (file.curr_buffer_count, file.max_buffer_chunk_size),
            (20, 0x20000)
        );
        assert!(file.clear_file_buffer());
        assert_eq!(file.curr_buffer_chunk_size(), 0);
    }
}
