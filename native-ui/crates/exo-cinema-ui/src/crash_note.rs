//! Test-only crash notes for the proof renders: which screen and size is being drawn, and, if the process faults
//! (an access violation the test harness can't report), the faulting module and a symbolized backtrace, written
//! beside the proof shots so a headless machine's run explains itself. The fault that ends the process is noted
//! as "fatal" by the unhandled-exception filter; the first few access violations anything sees are noted as
//! "first chance" too, in case a driver swallows its own or replaces the filter.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static DIR: OnceLock<PathBuf> = OnceLock::new();
static FIRST_CHANCE: AtomicU32 = AtomicU32::new(0);
static FATAL: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    next: *mut ExceptionRecord,
    address: *mut core::ffi::c_void,
    params: u32,
    info: [usize; 15],
}

#[repr(C)]
struct ExceptionPointers {
    record: *mut ExceptionRecord,
    context: *mut core::ffi::c_void,
}

type Handler = unsafe extern "system" fn(*mut ExceptionPointers) -> i32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn AddVectoredExceptionHandler(first: u32, handler: Handler) -> *mut core::ffi::c_void;
    fn SetUnhandledExceptionFilter(filter: Option<Handler>) -> Option<Handler>;
    fn GetModuleHandleExW(
        flags: u32,
        address: *const u16,
        module: *mut *mut core::ffi::c_void,
    ) -> i32;
    fn GetModuleFileNameW(module: *mut core::ffi::c_void, name: *mut u16, size: u32) -> u32;
}

const ACCESS_VIOLATION: u32 = 0xC000_0005;
const FROM_ADDRESS: u32 = 0x4;
const UNCHANGED_REFCOUNT: u32 = 0x2;

fn module_of(address: *mut core::ffi::c_void) -> String {
    let mut module = std::ptr::null_mut();
    // SAFETY: both calls only read the loader's module list for an address and write into our own buffer.
    unsafe {
        if GetModuleHandleExW(
            FROM_ADDRESS | UNCHANGED_REFCOUNT,
            address as *const u16,
            &mut module,
        ) == 0
        {
            return "unknown module".into();
        }
        let mut name = [0u16; 520];
        let len = GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) as usize;
        let path = String::from_utf16_lossy(&name[..len.min(name.len())]);
        let base = module as usize;
        format!("{path} +0x{:x}", (address as usize).wrapping_sub(base))
    }
}

/// Writes one note: the exception, where it hit, and the stack that led there.
///
/// # Safety
/// `info` must be the exception pointers Windows passed to the running handler.
unsafe fn note(info: *mut ExceptionPointers, when: &str) {
    // SAFETY: the caller passes the pointers Windows gave the handler, valid for the duration of the call.
    let (code, address, kind, target) = unsafe {
        let record = &*(*info).record;
        (record.code, record.address, record.info[0], record.info[1])
    };
    let Some(dir) = DIR.get() else { return };
    let what = match (code, kind) {
        (ACCESS_VIOLATION, 0) => format!("access violation reading 0x{target:x}"),
        (ACCESS_VIOLATION, 1) => format!("access violation writing 0x{target:x}"),
        (ACCESS_VIOLATION, 8) => format!("access violation executing 0x{target:x}"),
        _ => format!("exception 0x{code:08x}"),
    };
    let trace = std::backtrace::Backtrace::force_capture();
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("crash-backtrace.txt"))
    {
        let _ = writeln!(
            file,
            "{when}: {what} at {address:?} in {}\n{trace}\n",
            module_of(address)
        );
        let _ = file.sync_all();
    }
}

unsafe extern "system" fn first_chance(info: *mut ExceptionPointers) -> i32 {
    // SAFETY: Windows passes valid exception pointers to a vectored handler for the duration of the call.
    let code = unsafe { (*(*info).record).code };
    if code == ACCESS_VIOLATION && FIRST_CHANCE.fetch_add(1, Ordering::SeqCst) < 3 {
        // SAFETY: the same pointers, still inside the handler call.
        unsafe { note(info, "first chance") };
    }
    0 // keep searching: whoever handled it before still does
}

unsafe extern "system" fn fatal(info: *mut ExceptionPointers) -> i32 {
    if !FATAL.swap(true, Ordering::SeqCst) {
        // SAFETY: Windows passes valid exception pointers to the unhandled-exception filter.
        unsafe { note(info, "fatal") };
    }
    0 // let Windows end the process exactly as it would have
}

/// Arms the fault notes for this process; the first folder armed keeps them.
pub(crate) fn arm(dir: &Path) {
    if DIR.set(dir.to_path_buf()).is_ok() {
        // SAFETY: registering handlers with the documented signatures; they stay for the process lifetime.
        unsafe {
            AddVectoredExceptionHandler(1, first_chance);
            SetUnhandledExceptionFilter(Some(fatal));
        }
    }
}

/// Notes what is about to be drawn, flushed before the draw so a fault leaves the last line standing.
pub(crate) fn drawing(dir: &Path, what: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("progress.txt"))
    {
        let _ = writeln!(file, "{what}");
        let _ = file.sync_all();
    }
}
