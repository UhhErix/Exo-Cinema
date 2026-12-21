use std::io::{self, Read, Write};

pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

pub fn encode_frame(payload: &[u8]) -> io::Result<Vec<u8>> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame too large: {} bytes", payload.len()),
        ));
    }
    let len = payload.len() as u32;
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn decode_frame_len(header: [u8; 4]) -> io::Result<usize> {
    let len = u32::from_le_bytes(header) as usize;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid frame length: {len}"),
        ));
    }
    Ok(len)
}

pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> io::Result<()> {
    let frame = encode_frame(payload)?;
    writer.write_all(&frame)?;
    writer.flush()
}

pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 4];
    reader.read_exact(&mut header)?;
    let len = decode_frame_len(header)?;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

#[cfg(windows)]
mod win {
    use super::{decode_frame_len, encode_frame};
    use std::ffi::OsStr;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_PIPE_BUSY, GENERIC_READ,
        GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
    use windows_sys::Win32::System::Threading::{
        CreateEventW, INFINITE, ResetEvent, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
    };

    pub struct PipeHandle {
        raw: HANDLE,
        cancel_event: EventHandle,
    }

    unsafe impl Send for PipeHandle {}
    unsafe impl Sync for PipeHandle {}

    impl PipeHandle {
        pub fn connect(pipe_name: &str, timeout: Duration) -> io::Result<Arc<Self>> {
            Self::connect_with_access(pipe_name, timeout, GENERIC_READ | GENERIC_WRITE)
        }

        fn connect_with_access(
            pipe_name: &str,
            timeout: Duration,
            access: u32,
        ) -> io::Result<Arc<Self>> {
            let full = if pipe_name.starts_with(r"\\.\pipe\") {
                pipe_name.to_string()
            } else {
                format!(r"\\.\pipe\{pipe_name}")
            };
            let wide: Vec<u16> = OsStr::new(&full).encode_wide().chain(Some(0)).collect();
            let deadline = Instant::now() + timeout;

            let mut not_found_backoff_ms = 2u64;
            loop {
                let handle = unsafe {
                    CreateFileW(
                        wide.as_ptr(),
                        access,
                        0,
                        null(),
                        OPEN_EXISTING,
                        FILE_FLAG_OVERLAPPED,
                        null_mut(),
                    )
                };
                if handle != INVALID_HANDLE_VALUE {
                    let cancel_event = match EventHandle::new() {
                        Ok(ev) => ev,
                        Err(err) => {
                            unsafe {
                                CloseHandle(handle);
                            }
                            return Err(err);
                        }
                    };
                    return Ok(Arc::new(Self {
                        raw: handle,
                        cancel_event,
                    }));
                }
                let err = unsafe { GetLastError() };
                if Instant::now() >= deadline {
                    return Err(io::Error::from_raw_os_error(err as i32));
                }
                if err == ERROR_PIPE_BUSY {
                    unsafe {
                        WaitNamedPipeW(wide.as_ptr(), 150);
                    }
                } else if err == ERROR_FILE_NOT_FOUND {
                    std::thread::sleep(Duration::from_millis(not_found_backoff_ms));
                    not_found_backoff_ms = (not_found_backoff_ms * 2).min(16);
                } else {
                    return Err(io::Error::from_raw_os_error(err as i32));
                }
            }
        }

        pub fn cancel(&self) {
            self.cancel_event.signal();
            unsafe {
                CancelIoEx(self.raw, null());
            }
        }

        fn closing_error() -> io::Error {
            io::Error::new(io::ErrorKind::Interrupted, "cinema pipe closing")
        }

        fn wait_overlapped(
            &self,
            raw_event: HANDLE,
            ov: &OVERLAPPED,
            should_abort: &dyn Fn() -> bool,
            poll_abort: bool,
        ) -> io::Result<u32> {
            let handles = [raw_event, self.cancel_event.raw()];
            let slice_ms = if poll_abort { 50 } else { INFINITE };
            loop {
                if should_abort() {
                    unsafe {
                        CancelIoEx(self.raw, ov);
                    }
                    let mut transferred = 0u32;
                    unsafe {
                        GetOverlappedResult(self.raw, ov, &mut transferred, 1);
                    }
                    return Err(Self::closing_error());
                }
                let wait = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, slice_ms) };
                if wait == WAIT_OBJECT_0 {
                    let mut transferred = 0u32;
                    let done = unsafe { GetOverlappedResult(self.raw, ov, &mut transferred, 1) };
                    if done == 0 {
                        let wait_err = unsafe { GetLastError() };
                        return Err(io::Error::from_raw_os_error(wait_err as i32));
                    }
                    return Ok(transferred);
                }
                if wait == WAIT_OBJECT_0 + 1 {
                    unsafe {
                        CancelIoEx(self.raw, ov);
                    }
                    let mut transferred = 0u32;
                    unsafe {
                        GetOverlappedResult(self.raw, ov, &mut transferred, 1);
                    }
                    return Err(Self::closing_error());
                }
                if wait != WAIT_TIMEOUT {
                    unsafe {
                        CancelIoEx(self.raw, ov);
                    }
                    let mut transferred = 0u32;
                    unsafe {
                        GetOverlappedResult(self.raw, ov, &mut transferred, 1);
                    }
                    return Err(io::Error::last_os_error());
                }
            }
        }

        pub fn read_overlapped(
            &self,
            event: &EventHandle,
            buf: &mut [u8],
            should_abort: &dyn Fn() -> bool,
        ) -> io::Result<usize> {
            self.read_overlapped_inner(event, buf, should_abort, true)
        }

        fn read_overlapped_inner(
            &self,
            event: &EventHandle,
            buf: &mut [u8],
            should_abort: &dyn Fn() -> bool,
            poll_abort: bool,
        ) -> io::Result<usize> {
            if should_abort() {
                return Err(Self::closing_error());
            }
            let raw_event = event.raw();
            unsafe {
                ResetEvent(raw_event);
            }
            let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
            ov.hEvent = raw_event;
            let mut read = 0u32;
            let ok = unsafe {
                ReadFile(
                    self.raw,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut read,
                    &mut ov,
                )
            };
            if ok != 0 {
                return Ok(read as usize);
            }
            let err = unsafe { GetLastError() };
            if err != ERROR_IO_PENDING {
                return Err(io::Error::from_raw_os_error(err as i32));
            }
            Ok(self.wait_overlapped(raw_event, &ov, should_abort, poll_abort)? as usize)
        }

        pub fn read_overlapped_timeout(
            &self,
            event: &EventHandle,
            buf: &mut [u8],
            timeout_ms: u32,
        ) -> io::Result<Option<usize>> {
            let raw_event = event.raw();
            unsafe {
                ResetEvent(raw_event);
            }
            let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
            ov.hEvent = raw_event;
            let mut read = 0u32;
            let ok = unsafe {
                ReadFile(
                    self.raw,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut read,
                    &mut ov,
                )
            };
            if ok != 0 {
                return Ok(Some(read as usize));
            }
            let err = unsafe { GetLastError() };
            if err != ERROR_IO_PENDING {
                return Err(io::Error::from_raw_os_error(err as i32));
            }
            let wait = unsafe { WaitForSingleObject(raw_event, timeout_ms) };
            if wait == WAIT_OBJECT_0 {
                let done = unsafe { GetOverlappedResult(self.raw, &ov, &mut read, 1) };
                if done == 0 {
                    let wait_err = unsafe { GetLastError() };
                    return Err(io::Error::from_raw_os_error(wait_err as i32));
                }
                return Ok(Some(read as usize));
            }
            if wait == WAIT_TIMEOUT {
                unsafe {
                    CancelIoEx(self.raw, &ov);
                }
                let done = unsafe { GetOverlappedResult(self.raw, &ov, &mut read, 1) };
                if done != 0 && read > 0 {
                    return Ok(Some(read as usize));
                }
                return Ok(None);
            }
            Err(io::Error::last_os_error())
        }

        pub fn read_exact_overlapped(
            &self,
            event: &EventHandle,
            buf: &mut [u8],
            should_abort: &dyn Fn() -> bool,
        ) -> io::Result<()> {
            self.read_exact_overlapped_inner(event, buf, should_abort, true)
        }

        fn read_exact_overlapped_inner(
            &self,
            event: &EventHandle,
            mut buf: &mut [u8],
            should_abort: &dyn Fn() -> bool,
            poll_abort: bool,
        ) -> io::Result<()> {
            while !buf.is_empty() {
                let n = self.read_overlapped_inner(event, buf, should_abort, poll_abort)?;
                if n == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "cinema pipe eof",
                    ));
                }
                buf = &mut buf[n..];
            }
            Ok(())
        }

        pub fn write_all_overlapped(
            &self,
            event: &EventHandle,
            data: &[u8],
            should_abort: &dyn Fn() -> bool,
        ) -> io::Result<()> {
            self.write_all_overlapped_inner(event, data, should_abort, true)
        }

        pub(crate) fn write_all_overlapped_event_driven(
            &self,
            event: &EventHandle,
            data: &[u8],
            should_abort: &dyn Fn() -> bool,
        ) -> io::Result<()> {
            self.write_all_overlapped_inner(event, data, should_abort, false)
        }

        fn write_all_overlapped_inner(
            &self,
            event: &EventHandle,
            mut data: &[u8],
            should_abort: &dyn Fn() -> bool,
            poll_abort: bool,
        ) -> io::Result<()> {
            let raw_event = event.raw();
            while !data.is_empty() {
                if should_abort() {
                    return Err(Self::closing_error());
                }
                unsafe {
                    ResetEvent(raw_event);
                }
                let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
                ov.hEvent = raw_event;
                let mut written = 0u32;
                let ok = unsafe {
                    WriteFile(
                        self.raw,
                        data.as_ptr(),
                        data.len() as u32,
                        &mut written,
                        &mut ov,
                    )
                };
                if ok == 0 {
                    let err = unsafe { GetLastError() };
                    if err != ERROR_IO_PENDING {
                        return Err(io::Error::from_raw_os_error(err as i32));
                    }
                    written = self.wait_overlapped(raw_event, &ov, should_abort, poll_abort)?;
                }
                if written == 0 {
                    return Err(io::Error::new(io::ErrorKind::WriteZero, "pipe write zero"));
                }
                data = &data[written as usize..];
            }
            Ok(())
        }

        pub fn read_frame_overlapped(
            &self,
            event: &EventHandle,
            should_abort: &dyn Fn() -> bool,
        ) -> io::Result<Vec<u8>> {
            let mut header = [0u8; 4];
            self.read_exact_overlapped(event, &mut header, should_abort)?;
            let len = decode_frame_len(header)?;
            let mut payload = vec![0u8; len];
            self.read_exact_overlapped(event, &mut payload, should_abort)?;
            Ok(payload)
        }

        pub(crate) fn read_frame_overlapped_event_driven(
            &self,
            event: &EventHandle,
            should_abort: &dyn Fn() -> bool,
        ) -> io::Result<Vec<u8>> {
            let mut header = [0u8; 4];
            self.read_exact_overlapped_inner(event, &mut header, should_abort, false)?;
            let len = decode_frame_len(header)?;
            let mut payload = vec![0u8; len];
            self.read_exact_overlapped_inner(event, &mut payload, should_abort, false)?;
            Ok(payload)
        }

        pub fn write_frame_overlapped(
            &self,
            event: &EventHandle,
            payload: &[u8],
            should_abort: &dyn Fn() -> bool,
        ) -> io::Result<()> {
            let frame = encode_frame(payload)?;
            self.write_all_overlapped(event, &frame, should_abort)
        }
    }

    impl Drop for PipeHandle {
        fn drop(&mut self) {
            self.cancel_event.signal();
            unsafe {
                CancelIoEx(self.raw, null());
                CloseHandle(self.raw);
            }
        }
    }

    pub struct EventHandle(HANDLE);

    unsafe impl Send for EventHandle {}
    unsafe impl Sync for EventHandle {}

    impl EventHandle {
        pub fn new() -> io::Result<Self> {
            let h = unsafe { CreateEventW(null(), 1, 0, null()) };
            if h.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(h))
        }

        pub fn signal(&self) {
            unsafe {
                SetEvent(self.0);
            }
        }

        pub fn raw(&self) -> HANDLE {
            self.0
        }
    }

    impl Drop for EventHandle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
pub use win::{EventHandle, PipeHandle};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frame_encode_decode_roundtrip() {
        let payload = br#"{"cmd":"heartbeat"}"#;
        let encoded = encode_frame(payload).expect("encode");
        assert_eq!(encoded.len(), 4 + payload.len());
        assert_eq!(
            u32::from_le_bytes([encoded[0], encoded[1], encoded[2], encoded[3]]) as usize,
            payload.len()
        );

        let mut cursor = Cursor::new(encoded);
        let decoded = read_frame(&mut cursor).expect("decode");
        assert_eq!(decoded, payload);
    }

    #[test]
    fn frame_rejects_empty_and_oversized_lengths() {
        assert!(decode_frame_len(0u32.to_le_bytes()).is_err());
        assert!(decode_frame_len(((MAX_FRAME_BYTES as u32) + 1).to_le_bytes()).is_err());
        assert_eq!(
            decode_frame_len((MAX_FRAME_BYTES as u32).to_le_bytes()).expect("max valid"),
            MAX_FRAME_BYTES
        );
        let too_big = vec![0u8; MAX_FRAME_BYTES + 1];
        assert!(encode_frame(&too_big).is_err());
    }

    #[test]
    fn write_and_read_multiple_frames() {
        let mut buf = Vec::new();
        write_frame(&mut buf, br#"{"type":"hello"}"#).expect("write 1");
        write_frame(&mut buf, br#"{"type":"game","on":true}"#).expect("write 2");

        let mut cursor = Cursor::new(buf);
        assert_eq!(read_frame(&mut cursor).unwrap(), br#"{"type":"hello"}"#);
        assert_eq!(
            read_frame(&mut cursor).unwrap(),
            br#"{"type":"game","on":true}"#
        );
    }

    #[cfg(windows)]
    fn connect_pipe_pair(
        tag: &str,
    ) -> (
        std::sync::Arc<super::PipeHandle>,
        std::sync::mpsc::Sender<()>,
        std::thread::JoinHandle<()>,
    ) {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows_sys::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let pipe_name = format!("exo-cinema-pipe-test-{tag}-{}-{unique}", std::process::id());
        let full = format!(r"\\.\pipe\{pipe_name}");
        let wide: Vec<u16> = OsStr::new(&full).encode_wide().chain(Some(0)).collect();
        let server_handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                4096,
                4096,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
            }
            let _ = done_rx.recv_timeout(Duration::from_secs(5));
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        });
        let client = super::PipeHandle::connect(&pipe_name, Duration::from_secs(3))
            .expect("connect to test pipe");
        (client, done_tx, server)
    }

    #[cfg(windows)]
    #[test]
    fn overlapped_read_aborts_promptly_when_the_abort_flag_is_set() {
        use std::io;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, mpsc};
        use std::time::Duration;

        let (pipe, done_tx, server) = connect_pipe_pair("read-abort");
        let event = super::EventHandle::new().expect("event");
        let abort = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<(io::ErrorKind, String)>();
        let reader_pipe = Arc::clone(&pipe);
        let reader_abort = Arc::clone(&abort);
        let reader = std::thread::spawn(move || {
            let result =
                reader_pipe.read_frame_overlapped(&event, &|| reader_abort.load(Ordering::Acquire));
            let outcome = match result {
                Ok(_) => (io::ErrorKind::UnexpectedEof, "read completed".to_string()),
                Err(err) => (err.kind(), err.to_string()),
            };
            let _ = tx.send(outcome);
        });

        std::thread::sleep(Duration::from_millis(200));
        abort.store(true, Ordering::Release);
        let (kind, message) = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("blocked read must abort promptly");
        assert_eq!(kind, io::ErrorKind::Interrupted, "{message}");
        reader.join().expect("reader thread");
        drop(pipe);
        let _ = done_tx.send(());
        server.join().expect("server thread");
    }

    #[cfg(windows)]
    #[test]
    fn overlapped_write_aborts_promptly_when_the_abort_flag_is_set() {
        use std::io;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, mpsc};
        use std::time::Duration;

        let (pipe, done_tx, server) = connect_pipe_pair("write-abort");
        let event = super::EventHandle::new().expect("event");
        let abort = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<(io::ErrorKind, String)>();
        let writer_pipe = Arc::clone(&pipe);
        let writer_abort = Arc::clone(&abort);
        let writer = std::thread::spawn(move || {
            // Far larger than the test pipe buffer and never read by the
            // server, so the write stays pending until it is aborted.
            let payload = vec![7u8; 2 * 1024 * 1024];
            let result = writer_pipe
                .write_frame_overlapped(&event, &payload, &|| writer_abort.load(Ordering::Acquire));
            let outcome = match result {
                Ok(()) => (io::ErrorKind::UnexpectedEof, "write completed".to_string()),
                Err(err) => (err.kind(), err.to_string()),
            };
            let _ = tx.send(outcome);
        });

        std::thread::sleep(Duration::from_millis(250));
        abort.store(true, Ordering::Release);
        let (kind, message) = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("blocked write must abort promptly");
        assert_eq!(kind, io::ErrorKind::Interrupted, "{message}");
        writer.join().expect("writer thread");
        drop(pipe);
        let _ = done_tx.send(());
        server.join().expect("server thread");
    }
}
