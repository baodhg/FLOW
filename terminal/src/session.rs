use crate::process_tree::ProcessTree;
use crate::{OutputActivity, OutputCopy, TerminalError, TerminalExitStatus, lock_error};
use portable_pty::{Child, MasterPty, PtySize};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Tail {
    pub(crate) bytes: VecDeque<u8>,
    pub(crate) discarded: u64,
}

impl Tail {
    fn take_bytes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.bytes).into()
    }

    pub(crate) fn whole_lines(&self) -> Self {
        let line_end = self.bytes.iter().position(|byte| *byte == b'\n');
        let cut = match line_end {
            Some(end) if self.discarded > 0 => end + 1,
            _ => 0,
        };
        Self {
            bytes: self.bytes.iter().skip(cut).copied().collect(),
            discarded: self.discarded + cut as u64,
        }
    }

    fn push(&mut self, bytes: &[u8], limit: usize) {
        let kept = &bytes[bytes.len().saturating_sub(limit)..];
        let overflow = (self.bytes.len() + kept.len()).saturating_sub(limit);
        self.bytes.drain(..overflow);
        self.bytes.extend(kept);
        self.discarded += (overflow + bytes.len() - kept.len()) as u64;
    }
}

pub(crate) struct OutputBuffer {
    heading: Vec<u8>,
    is_heading_read: bool,
    unread: Tail,
    copy: Tail,
    copy_limit: usize,
    was_read: bool,
    closed: bool,
    changed: Instant,
}

impl OutputBuffer {
    pub(crate) fn new(heading: Vec<u8>, copy_limit: usize) -> Self {
        Self {
            is_heading_read: heading.is_empty(),
            heading,
            unread: Tail::default(),
            copy: Tail::default(),
            copy_limit,
            was_read: false,
            closed: false,
            changed: Instant::now(),
        }
    }
}

pub(crate) struct Session {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    process_group: u32,
    token: String,
    reader_thread: Mutex<Option<JoinHandle<()>>>,
    stopped: Mutex<bool>,
    exit_status: Mutex<Option<TerminalExitStatus>>,
    output_state: Option<Arc<OutputState>>,
}

impl Session {
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn new(
        master: Box<dyn MasterPty + Send>,
        child: Box<dyn Child + Send + Sync>,
        writer: Box<dyn Write + Send>,
        output: OutputBuffer,
        capacity: usize,
        process_group: u32,
        token: String,
        mut reader: Box<dyn Read + Send>,
    ) -> Self {
        let session = Self {
            master: Mutex::new(Some(master)),
            child: Mutex::new(child),
            writer: Mutex::new(Some(writer)),
            process_group,
            token,
            reader_thread: Mutex::new(None),
            stopped: Mutex::new(false),
            exit_status: Mutex::new(None),
            output_state: None,
        };
        let output = Arc::new(OutputState {
            output: Mutex::new(output),
            ready: Condvar::new(),
            capacity,
        });
        let thread_output = Arc::clone(&output);
        let reader_thread = thread::spawn(move || {
            let mut chunk = [0; 8192];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => thread_output.push(&chunk[..count]),
                }
            }
            thread_output.close();
        });
        let mut session = session;
        session.reader_thread = Mutex::new(Some(reader_thread));
        session.output_state = Some(output);
        session
    }

    pub(crate) fn process_group(&self) -> u32 {
        self.process_group
    }

    pub(crate) fn write_all(&self, bytes: &[u8]) -> Result<(), TerminalError> {
        let mut writer = self.writer.lock().map_err(lock_error)?;
        let output = writer
            .as_mut()
            .ok_or_else(|| TerminalError("terminal is closed".into()))?;
        output.write_all(bytes)?;
        output.flush()?;
        Ok(())
    }

    pub(crate) fn process_id(&self) -> Result<u32, TerminalError> {
        self.child
            .lock()
            .map_err(lock_error)?
            .process_id()
            .ok_or_else(|| TerminalError("terminal process id is unavailable".into()))
    }

    pub(crate) fn foreground_group(&self) -> Result<Option<u32>, TerminalError> {
        Ok(self
            .master
            .lock()
            .map_err(lock_error)?
            .as_ref()
            .and_then(|master| master.process_group_leader())
            .and_then(|group| u32::try_from(group).ok()))
    }

    pub(crate) fn try_exit_status(&self) -> Result<Option<TerminalExitStatus>, TerminalError> {
        let mut stored = self.exit_status.lock().map_err(lock_error)?;
        if stored.is_none()
            && let Some(status) = self.child.lock().map_err(lock_error)?.try_wait()?
        {
            *stored = Some(TerminalExitStatus {
                exit_code: status.exit_code(),
                signal: status.signal().map(str::to_owned),
            });
        }
        Ok(stored.clone())
    }

    pub(crate) fn resize(&self, rows: u16, columns: u16) -> Result<(), TerminalError> {
        let master = self.master.lock().map_err(lock_error)?;
        master
            .as_ref()
            .ok_or_else(|| TerminalError("terminal is closed".into()))?
            .resize(PtySize {
                rows,
                cols: columns,
                pixel_width: 0,
                pixel_height: 0,
            })?;
        Ok(())
    }

    pub(crate) fn next_output(&self, timeout: Duration) -> Result<Option<Vec<u8>>, TerminalError> {
        let output = self
            .output_state
            .as_ref()
            .ok_or_else(|| TerminalError("terminal output is unavailable".into()))?;
        let mut state = output.output.lock().map_err(lock_error)?;
        state.was_read = true;
        if !std::mem::replace(&mut state.is_heading_read, true) {
            return Ok(Some(state.heading.clone()));
        }
        if state.unread.bytes.is_empty() && !state.closed {
            let (next, _) = output
                .ready
                .wait_timeout(state, timeout)
                .map_err(lock_error)?;
            state = next;
        }
        if state.unread.bytes.is_empty() && state.closed {
            return Ok(None);
        }
        Ok(Some(state.unread.take_bytes()))
    }

    pub(crate) fn discarded_bytes(&self) -> u64 {
        self.output_state
            .as_ref()
            .and_then(|state| {
                state
                    .output
                    .lock()
                    .ok()
                    .map(|buffer| buffer.unread.discarded)
            })
            .unwrap_or(0)
    }

    pub(crate) fn output_copy(&self) -> OutputCopy {
        self.output_state
            .as_ref()
            .and_then(|state| state.output.lock().ok())
            .map(|buffer| OutputCopy {
                bytes: buffer.copy.bytes.iter().copied().collect(),
                discarded: buffer.copy.discarded,
            })
            .unwrap_or_default()
    }

    pub(crate) fn rewind(&self) -> Result<bool, TerminalError> {
        let output = self
            .output_state
            .as_ref()
            .ok_or_else(|| TerminalError("terminal output is unavailable".into()))?;
        let mut state = output.output.lock().map_err(lock_error)?;
        if !state.was_read {
            return Ok(false);
        }
        state.is_heading_read = state.heading.is_empty();
        state.unread = state.copy.whole_lines();
        output.ready.notify_all();
        Ok(state.unread.discarded > 0)
    }

    pub(crate) fn shrink_by_one_row(&self) -> Result<(), TerminalError> {
        let size = {
            let master = self.master.lock().map_err(lock_error)?;
            let Some(master) = master.as_ref() else {
                return Ok(());
            };
            master.get_size()?
        };
        self.resize(size.rows.saturating_sub(1).max(1), size.cols)
    }

    pub(crate) fn output_activity(&self) -> Option<OutputActivity> {
        let buffer = self.output_state.as_ref()?.output.lock().ok()?;
        Some(OutputActivity {
            quiet_for: buffer.changed.elapsed(),
            closed: buffer.closed,
        })
    }

    pub(crate) fn stop(&self) -> Result<(), TerminalError> {
        let mut stopped = self.stopped.lock().map_err(lock_error)?;
        if *stopped {
            return Ok(());
        }
        *stopped = true;
        let stopped_tree = ProcessTree::new(self.process_group, self.token.as_str()).stop();
        if let Ok(mut child) = self.child.lock() {
            let _ = child.wait();
        }
        if let Ok(mut writer) = self.writer.lock() {
            writer.take();
        }
        if let Ok(mut master) = self.master.lock() {
            master.take();
        }
        if let Ok(mut reader) = self.reader_thread.lock()
            && let Some(handle) = reader.take()
        {
            let _ = handle.join();
        }
        stopped_tree
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

struct OutputState {
    output: Mutex<OutputBuffer>,
    ready: Condvar,
    capacity: usize,
}

impl OutputState {
    fn push(&self, bytes: &[u8]) {
        if let Ok(mut output) = self.output.lock() {
            output.changed = Instant::now();
            output.unread.push(bytes, self.capacity);
            let copy_limit = output.copy_limit;
            if copy_limit > 0 {
                output.copy.push(bytes, copy_limit);
            }
            self.ready.notify_all();
        }
    }

    fn close(&self) {
        if let Ok(mut output) = self.output.lock() {
            output.closed = true;
            self.ready.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OutputState;
    use std::sync::{Condvar, Mutex};

    #[test]
    fn scrollback_xử_lý_tám_mib_và_đếm_chính_xác_byte_bị_loại() {
        let capacity = 2 * 1024 * 1024;
        let input = vec![b'x'; 8 * 1024 * 1024];
        let state = OutputState {
            output: Mutex::new(super::OutputBuffer::new(Vec::new(), 0)),
            ready: Condvar::new(),
            capacity,
        };
        state.push(&input);
        match state.output.lock() {
            Ok(output) => {
                assert_eq!(output.unread.bytes.len(), capacity);
                assert_eq!(
                    output.unread.discarded,
                    input.len() as u64 - capacity as u64
                );
            }
            Err(_) => panic!("scrollback state lock was poisoned"),
        }
    }

    #[test]
    fn chuyển_bộ_đệm_cho_bên_đọc_và_giữ_số_byte_đã_bỏ() {
        let mut tail = super::Tail::default();
        tail.push(b"abcdef", 6);
        tail.push(b"ghij", 6);
        assert_eq!(tail.take_bytes(), b"efghij");
        assert_eq!(tail.bytes.capacity(), 0);
        tail.push(b"kl", 6);
        assert_eq!(tail.take_bytes(), b"kl");
        assert_eq!(tail.discarded, 4);
    }
}
