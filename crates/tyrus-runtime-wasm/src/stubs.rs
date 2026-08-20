//! Stubs for modules unavailable in the WASM sandbox.
//! All functions return an error indicator or safe default.

use crate::types::alloc_c_string;
use std::ffi::{c_char, c_void};
use std::ptr;

// ── format string processor ─────────────────────────────────────────────────

/// Trait for writing formatted bytes — implemented by stdout/stderr targets and
/// by a memory buffer for `snprintf`/`sprintf`.
pub(crate) trait ByteSink {
    unsafe fn write_slice(&mut self, bytes: &[u8]);
}

#[derive(Clone, Copy)]
pub(crate) enum OutputTarget {
    Stdout,
    Stderr,
}

impl OutputTarget {
    pub(crate) unsafe fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_slice(bytes);
    }
}

impl ByteSink for OutputTarget {
    #[inline]
    unsafe fn write_slice(&mut self, bytes: &[u8]) {
        match self {
            OutputTarget::Stdout => crate::output::write_stdout(bytes),
            OutputTarget::Stderr => crate::output::write_stderr(bytes),
        }
    }
}

/// Writer that appends to a fixed-size memory buffer, tracking bytes written.
#[cfg(target_arch = "wasm32")]
struct BufWriter {
    ptr: *mut u8,
    capacity: usize,
    pos: usize,
}

#[cfg(target_arch = "wasm32")]
impl ByteSink for BufWriter {
    #[inline]
    unsafe fn write_slice(&mut self, bytes: &[u8]) {
        let remaining = self.capacity.saturating_sub(self.pos);
        let copy_len = bytes.len().min(remaining);
        if copy_len > 0 {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), self.ptr.add(self.pos), copy_len);
        }
        self.pos += bytes.len();
    }
}

/// Write an i64 as a decimal string to any sink. Returns bytes written.
#[cfg(target_arch = "wasm32")]
unsafe fn emit_i64(sink: &mut impl ByteSink, mut val: i64) -> i32 {
    let mut buf = [0u8; 24];
    let mut pos = 24;
    let negative = val < 0;
    if negative {
        val = -val;
    }
    let mut n = val as u64;
    if n == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while n > 0 {
            pos -= 1;
            buf[pos] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    if negative {
        pos -= 1;
        buf[pos] = b'-';
    }
    let len = 24 - pos;
    sink.write_slice(&buf[pos..24]);
    len as i32
}

/// Write a u64 as a decimal string to any sink. Returns bytes written.
#[cfg(target_arch = "wasm32")]
unsafe fn emit_u64(sink: &mut impl ByteSink, mut val: u64) -> i32 {
    let mut buf = [0u8; 24];
    let mut pos = 24;
    if val == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while val > 0 {
            pos -= 1;
            buf[pos] = b'0' + (val % 10) as u8;
            val /= 10;
        }
    }
    let len = 24 - pos;
    sink.write_slice(&buf[pos..24]);
    len as i32
}

/// Core printf-style formatter. Processes %s, %d, %u, %lld, %llu, %%.
/// Returns number of bytes written.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string; `varargs` must point to
/// the stack-passed variadic arguments matching the format specifiers.
#[cfg(target_arch = "wasm32")]
unsafe fn format_into(
    sink: &mut impl ByteSink,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    if format.is_null() {
        return 0;
    }
    let mut written = 0i32;
    let mut arg_ptr = varargs as *const u8;
    let mut i = 0;
    loop {
        let ch = *format.add(i) as u8;
        if ch == 0 {
            break;
        }
        if ch == b'%' {
            i += 1;
            let spec = *format.add(i) as u8;
            match spec {
                b's' => {
                    let s_ptr = *(arg_ptr as *const *const c_char);
                    arg_ptr = arg_ptr.add(4);
                    if s_ptr.is_null() {
                        sink.write_slice(b"(null)");
                        written += 7;
                    } else {
                        let mut slen = 0;
                        while *s_ptr.add(slen) != 0 {
                            slen += 1;
                        }
                        if slen > 0 {
                            sink.write_slice(core::slice::from_raw_parts(s_ptr as *const u8, slen));
                        }
                        written += slen as i32;
                    }
                }
                b'd' | b'i' => {
                    let val = *(arg_ptr as *const i32);
                    arg_ptr = arg_ptr.add(4);
                    written += emit_i64(sink, val as i64);
                }
                b'u' => {
                    let val = *(arg_ptr as *const u32);
                    arg_ptr = arg_ptr.add(4);
                    written += emit_u64(sink, val as u64);
                }
                b'l' => {
                    i += 1;
                    let spec2 = *format.add(i) as u8;
                    if spec2 == b'l' {
                        i += 1;
                        let spec3 = *format.add(i) as u8;
                        match spec3 {
                            b'd' | b'i' => {
                                let val = (arg_ptr as *const i64).read_unaligned();
                                arg_ptr = arg_ptr.add(8);
                                written += emit_i64(sink, val);
                            }
                            b'u' => {
                                let val = (arg_ptr as *const u64).read_unaligned();
                                arg_ptr = arg_ptr.add(8);
                                written += emit_u64(sink, val);
                            }
                            _ => {
                                sink.write_slice(b"%ll");
                                written += 3;
                            }
                        }
                    } else {
                        sink.write_slice(b"%");
                        written += 1;
                        sink.write_slice(core::slice::from_ref(&spec2));
                        written += 1;
                    }
                }
                b'%' => {
                    sink.write_slice(b"%");
                    written += 1;
                }
                _ => {
                    sink.write_slice(b"%");
                    written += 1;
                    sink.write_slice(core::slice::from_ref(&spec));
                    written += 1;
                }
            }
        } else {
            let start = i;
            loop {
                let c = *format.add(i) as u8;
                if c == 0 || c == b'%' {
                    break;
                }
                i += 1;
            }
            let slice = core::slice::from_raw_parts(format.add(start) as *const u8, i - start);
            sink.write_slice(slice);
            written += (i - start) as i32;
            continue;
        }
        i += 1;
    }
    written
}

// ── libc stubs needed by codegen ─────────────────────────────────────────────

/// Minimal printf implementation for WASM sandbox.
/// Accepts 2 args because LLVM lowers `printf(ptr, ...)` to `(ptr, ptr) -> i32`
/// on wasm32 — second ptr is the hidden variadic args pointer.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn printf(format: *const c_char, varargs: *const c_void) -> i32 {
    let mut sink = OutputTarget::Stdout;
    format_into(&mut sink, format, varargs)
}

/// Minimal fprintf for WASM sandbox.
/// Accepts 3 args to match LLVM lowering of `fprintf(ptr, ptr, ...)`.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn fprintf(
    _stream: *mut c_void,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    let mut sink = OutputTarget::Stdout;
    format_into(&mut sink, format, varargs)
}

/// Minimal dprintf for WASM sandbox.
/// Matches libc signature: `dprintf(int fd, const char *format, ...)`.
/// fd=2 (stderr) writes to stderr capture; all other fds go to stdout.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn dprintf(fd: i32, format: *const c_char, varargs: *const c_void) -> i32 {
    let mut sink = if fd == 2 {
        OutputTarget::Stderr
    } else {
        OutputTarget::Stdout
    };
    format_into(&mut sink, format, varargs)
}

/// Minimal sprintf for WASM sandbox.
/// Writes formatted output to `buf`. Processes format specifiers like printf.
///
/// # Safety
/// `buf` must be writable, `format` must be valid.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn sprintf(
    buf: *mut c_char,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    if buf.is_null() {
        return 0;
    }
    let mut sink = BufWriter {
        ptr: buf as *mut u8,
        capacity: usize::MAX,
        pos: 0,
    };
    let written = format_into(&mut sink, format, varargs);
    *buf.add(sink.pos) = 0;
    written
}

/// Minimal snprintf for WASM sandbox.
/// LLVM declares `snprintf(ptr, i64, ptr, ...)` — size is i64 on wasm32.
/// When buf is null or size is 0, returns the number of bytes that would
/// have been written (measurement mode used by template strings).
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn snprintf(
    buf: *mut c_char,
    size: i64,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    let cap = size.max(0) as usize;
    if format.is_null() {
        return 0;
    }
    if buf.is_null() || cap == 0 {
        let mut sink = BufWriter {
            ptr: buf as *mut u8,
            capacity: 0,
            pos: 0,
        };
        return format_into(&mut sink, format, varargs);
    }
    let mut sink = BufWriter {
        ptr: buf as *mut u8,
        capacity: cap.saturating_sub(1),
        pos: 0,
    };
    let written = format_into(&mut sink, format, varargs);
    *buf.add(sink.pos.min(cap - 1)) = 0;
    written
}

/// Minimal puts for WASM sandbox.
/// Writes the string plus a newline to the stdout capture buffer.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn puts(s: *const c_char) -> i32 {
    if !s.is_null() {
        let mut len = 0;
        while *s.add(len) != 0 {
            len += 1;
        }
        if len > 0 {
            crate::output::write_stdout(core::slice::from_raw_parts(s as *const u8, len));
        }
        crate::output::write_stdout(b"\n");
    }
    0
}

/// Minimal putchar for WASM sandbox.
/// Writes the character to the stdout capture buffer.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn putchar(c: i32) -> i32 {
    let byte = (c & 0xFF) as u8;
    crate::output::write_stdout(core::slice::from_ref(&byte));
    c
}

/// Minimal malloc for WASM sandbox (delegates to dlmalloc via std::alloc).
///
/// # Safety
/// `size` must be a valid allocation size.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    use std::alloc::{alloc, Layout};
    let layout = Layout::from_size_align_unchecked(size.max(1), 1);
    alloc(layout).cast()
}

/// Minimal free for WASM sandbox — no-op.
///
/// The WASM sandbox is ephemeral (one program execution per instance) and the
/// browser reclaims all memory when the `WebAssembly.Instance` is destroyed.
/// A real `dealloc` requires the original `Layout`, which C's `free` never
/// receives; using a wrong layout corrupts dlmalloc's heap metadata, causing
/// traps on subsequent allocations.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn free(_ptr: *mut c_void) {}

/// Minimal realloc for WASM sandbox.
/// Since `free` is a no-op (no layout tracking), we allocate new memory and
/// copy the old contents rather than calling Rust's `realloc` with a wrong
/// layout.
///
/// # Safety
/// `ptr` must be null or a previously returned allocation.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void {
    use std::alloc::{alloc, Layout};
    if ptr.is_null() {
        let layout = Layout::from_size_align_unchecked(size.max(1), 1);
        alloc(layout).cast()
    } else {
        let new_layout = Layout::from_size_align_unchecked(size.max(1), 1);
        let new_ptr = alloc(new_layout);
        if !new_ptr.is_null() {
            core::ptr::copy_nonoverlapping(ptr as *const u8, new_ptr, size);
        }
        new_ptr.cast()
    }
}

/// Minimal calloc for WASM sandbox.
/// Codegen declares `calloc(usize, usize) -> ptr` — must match `usize` width.
///
/// # Safety
/// `nmemb` and `size` must be valid.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn calloc(nmemb: usize, size: usize) -> *mut c_void {
    use std::alloc::{alloc_zeroed, Layout};
    let total = (nmemb as u64).saturating_mul(size as u64) as usize;
    let layout = Layout::from_size_align_unchecked(total.max(1), 1);
    alloc_zeroed(layout).cast()
}

/// Minimal strdup for WASM sandbox.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strdup(s: *const c_char) -> *mut c_char {
    if s.is_null() {
        return ptr::null_mut();
    }
    let mut len = 0;
    while *s.add(len) != 0 {
        len += 1;
    }
    let buf = malloc(len + 1);
    if buf.is_null() {
        return ptr::null_mut();
    }
    ptr::copy_nonoverlapping(s, buf.cast(), len + 1);
    buf.cast()
}

/// Minimal strcmp for WASM sandbox.
///
/// # Safety
/// Both `a` and `b` must be valid NUL-terminated C strings.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strcmp(a: *const c_char, b: *const c_char) -> i32 {
    if a.is_null() || b.is_null() {
        return 0;
    }
    let mut i = 0;
    loop {
        let ca = *a.add(i);
        let cb = *b.add(i);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
        if ca == 0 {
            return 0;
        }
        i += 1;
    }
}

/// Minimal strncmp for WASM sandbox.
///
/// # Safety
/// Both `a` and `b` must be valid NUL-terminated C strings.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strncmp(a: *const c_char, b: *const c_char, n: usize) -> i32 {
    if a.is_null() || b.is_null() {
        return 0;
    }
    for i in 0..n {
        let ca = *a.add(i);
        let cb = *b.add(i);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
        if ca == 0 {
            return 0;
        }
    }
    0
}

/// Minimal strlen for WASM sandbox.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strlen(s: *const c_char) -> usize {
    if s.is_null() {
        return 0;
    }
    let mut i = 0;
    while *s.add(i) != 0 {
        i += 1;
    }
    i
}

/// Minimal strcpy for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut i = 0;
    loop {
        let c = *src.add(i);
        *dst.add(i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    dst
}

/// Minimal strcat for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable and NUL-terminated.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strcat(dst: *mut c_char, src: *const c_char) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut end = 0;
    while *dst.add(end) != 0 {
        end += 1;
    }
    let mut i = 0;
    loop {
        let c = *src.add(i);
        *dst.add(end + i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    dst
}

/// Minimal strncat for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable and NUL-terminated.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strncat(dst: *mut c_char, src: *const c_char, n: usize) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut end = 0;
    while *dst.add(end) != 0 {
        end += 1;
    }
    let mut i = 0;
    while i < n {
        let c = *src.add(i);
        *dst.add(end + i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    dst
}

/// Minimal strncpy for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable with `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strncpy(dst: *mut c_char, src: *const c_char, n: usize) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut i = 0;
    while i < n {
        let c = *src.add(i);
        *dst.add(i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    while i < n {
        *dst.add(i) = 0;
        i += 1;
    }
    dst
}

/// Minimal memcpy for WASM sandbox.
///
/// # Safety
/// `dst` and `src` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    core::ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, n);
    dst
}

/// Minimal memmove for WASM sandbox.
///
/// # Safety
/// `dst` and `src` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    core::ptr::copy(src as *const u8, dst as *mut u8, n);
    dst
}

/// Minimal memset for WASM sandbox.
///
/// # Safety
/// `dst` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memset(dst: *mut c_void, c: i32, n: usize) -> *mut c_void {
    core::ptr::write_bytes(dst as *mut u8, c as u8, n);
    dst
}

/// Minimal memcmp for WASM sandbox.
///
/// # Safety
/// Both `a` and `b` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    let a = a as *const u8;
    let b = b as *const u8;
    for i in 0..n {
        let ca = *a.add(i);
        let cb = *b.add(i);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
    }
    0
}

/// Minimal abs for WASM sandbox.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn abs(x: i32) -> i32 {
    x.abs()
}

/// Minimal labs for WASM sandbox.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn labs(x: i64) -> i64 {
    x.abs()
}

/// fflush stub — no-op in WASM sandbox (output is captured immediately).
///
/// # Safety
/// `stream` is ignored.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn fflush(_stream: *mut c_void) -> i32 {
    0
}

/// perror stub — writes to stderr in WASM sandbox.
///
/// # Safety
/// `msg` must be a valid NUL-terminated C string or null.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn perror(msg: *const c_char) {
    if !msg.is_null() && *msg != 0 {
        let mut sink = OutputTarget::Stderr;
        sink.write_slice(b"error: ");
        let mut len = 0;
        while *msg.add(len) != 0 {
            len += 1;
        }
        sink.write_slice(std::slice::from_raw_parts(msg as *const u8, len));
        sink.write_slice(b"\n");
    }
}

/// exit stub — triggers a WASM trap in the sandbox.
///
/// # Safety
/// `code` is the exit code (ignored — trap is unconditional).
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn exit(_code: i32) -> ! {
    crate::panic::tyrus_panic(c"exit() called in WASM sandbox".as_ptr());
}

// ── FS stubs ────────────────────────────────────────────────────────────────

macro_rules! fs_stub {
    ($name:ident, $ret:ty, $default:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(_: *const c_char, _: *const c_char) -> $ret {
            $default
        }
    };
}

fs_stub!(tyrus_fs_read_file, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_read_file_sync, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_write_file, i32, -1);
fs_stub!(tyrus_fs_write_file_sync, i32, -1);
fs_stub!(tyrus_fs_append_file, i32, -1);
fs_stub!(tyrus_fs_exists, i64, 0);
fs_stub!(tyrus_fs_stat, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_metadata, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_mkdir, i32, -1);
fs_stub!(tyrus_fs_rm, i32, -1);
fs_stub!(tyrus_fs_remove_all, i32, -1);
fs_stub!(tyrus_fs_mv, i32, -1);
fs_stub!(tyrus_fs_cp, i32, -1);
fs_stub!(tyrus_fs_readdir, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_glob, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_search, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_temp_dir, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_temp_file, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_resolve_path, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_canonicalize, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_chmod, i32, -1);
fs_stub!(tyrus_fs_chown, i32, -1);
fs_stub!(tyrus_fs_hard_link, i32, -1);
fs_stub!(tyrus_fs_symlink, i32, -1);
fs_stub!(tyrus_fs_readlink, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_diff, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_disk_usage, i64, -1);
fs_stub!(tyrus_fs_mime, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_atomic_write, i32, -1);
fs_stub!(tyrus_fs_watch, i32, -1);
fs_stub!(tyrus_fs_watcher_close, i32, -1);

#[no_mangle]
pub unsafe extern "C" fn tyrus_fs_take_error() -> *mut c_char {
    ptr::null_mut()
}

// ── OS stubs ────────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_platform() -> *mut c_char {
    alloc_c_string("wasm")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_arch() -> *mut c_char {
    alloc_c_string("wasm32")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_system_name() -> *mut c_char {
    alloc_c_string("WebAssembly")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_release() -> *mut c_char {
    alloc_c_string("unknown")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_hostname() -> *mut c_char {
    alloc_c_string("playground")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_user_name() -> *mut c_char {
    alloc_c_string("user")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_whoami() -> *mut c_char {
    alloc_c_string("user")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_home_dir() -> *mut c_char {
    alloc_c_string("/home/user")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_temp_dir() -> *mut c_char {
    alloc_c_string("/tmp")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_language() -> *mut c_char {
    alloc_c_string("en")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_locale() -> *mut c_char {
    alloc_c_string("en-US")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_uptime() -> u64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_total_mem() -> u64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_free_mem() -> u64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_cpus() -> *mut c_char {
    alloc_c_string("[]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_cpu_temp() -> f64 {
    0.0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_load_avg() -> *mut c_char {
    alloc_c_string("[0.0, 0.0, 0.0]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_battery() -> *mut c_char {
    alloc_c_string("{}")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_network_interfaces() -> *mut c_char {
    alloc_c_string("[]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_user_info() -> *mut c_char {
    alloc_c_string("{}")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_clipboard_read() -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_clipboard_write(_: *const c_char) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_notify(_: *const c_char, _: *const c_char, _: i32) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_open_url(_: *const c_char) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_reveal_in_folder(_: *const c_char) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_trash(_: *const c_char) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_terminal_size() -> *mut c_char {
    alloc_c_string("{\"width\":80,\"height\":24}")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_is_dark_mode() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_is_screen_locked() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_is_session_locked() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_has_capability(_: *const c_char) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_system_fonts() -> *mut c_char {
    alloc_c_string("[]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_accessible_color_contrast(_: f64, _: f64, _: f64) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_allow_sleep() -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_prevent_sleep() -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_request_attention(_: i32) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_clear_error() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_take_error() -> *mut c_char {
    ptr::null_mut()
}

// ── Process stubs ───────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_pid() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_ppid() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_cwd() -> *mut c_char {
    alloc_c_string("/")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_argv() -> *mut c_char {
    alloc_c_string("[]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_uptime() -> f64 {
    0.0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_memory_usage() -> *mut c_char {
    alloc_c_string("{}")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_cpu_usage() -> *mut c_char {
    alloc_c_string("{}")
}

// ── Env stubs ───────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_init(_path: *const c_char) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_init_sealed(
    _project: *const c_char,
    _fingerprint: *const c_char,
) {
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_require(
    _name: *const c_char,
    _type_code: i32,
    _message: *const c_char,
) {
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_str(_: *const c_char) -> *mut c_char {
    // Return an empty string instead of null — the generated boilerplate
    // immediately calls strcmp() on the result, and strcmp(null, ...) is UB.
    static EMPTY: [u8; 1] = [0];
    EMPTY.as_ptr() as *mut c_char
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_i64(_: *const c_char) -> *mut i64 {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_u64(_: *const c_char) -> *mut u64 {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_f64(_: *const c_char) -> *mut f64 {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_bool(_: *const c_char) -> *mut i64 {
    ptr::null_mut()
}

// ── HTTP stubs ──────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_new() -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_free(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_listen(_: *mut c_void, _: *const c_char, _: i32) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_all(
    _: *mut c_void,
    _: *const c_char,
    _: *const c_char,
    _: *const c_char,
    _: *const c_char,
) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_cors(
    _: *mut c_void,
    _: *const c_char,
    _: *const c_char,
    _: *const c_char,
    _: *const c_char,
    _: i32,
    _: i32,
) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_fallback(_: *mut c_void, _: *const c_char) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_error(
    _: *mut c_void,
    _: i32,
    _: *const c_char,
    _: *const c_char,
) {
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_set_cookie(
    _: *mut c_void,
    _: *const c_char,
    _: *const c_char,
    _: *const c_char,
) {
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_clear_cookie(_: *mut c_void, _: *const c_char) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_own_response_body(_: *mut c_void) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_set_validation_error(_: *mut c_void, _: *const c_char) {}

// ── Crypto stubs ────────────────────────────────────────────────────────────

macro_rules! crypto_stub_ret_null {
    ($name:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name() -> *mut c_char {
            ptr::null_mut()
        }
    };
}

crypto_stub_ret_null!(tyrus_crypto_take_error);
crypto_stub_ret_null!(tyrus_crypto_clear_error);

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_random_float() -> f64 {
    0.0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_random_int() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_random_bytes(_: usize) -> *mut u8 {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_uuidv4() -> *mut c_char {
    alloc_c_string("00000000-0000-0000-0000-000000000000")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_uuidv7() -> *mut c_char {
    alloc_c_string("00000000-0000-0000-0000-000000000000")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_ulid() -> *mut c_char {
    alloc_c_string("00000000000000000000000000")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_encode_utf8(_: *const c_char) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_decode_utf8(_: *const u8, _: usize) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_timing_safe_equal(
    _: *const u8,
    _: *const u8,
    _: usize,
) -> i64 {
    0
}

// ── Tasks stubs ─────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_tasks_sleep(_: u64) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_tasks_cancel() {}

// ── CLI stubs ───────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_stdout_is_terminal() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stdout_lock_begin() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stdout_lock_end() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stderr_lock_begin() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stderr_lock_end() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_console_stderr_color_enabled() -> i32 {
    0
}

// ── Style stubs ─────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_style(_: *const c_char, _: *const c_char) -> *mut c_char {
    alloc_c_string("")
}

// ── Figlet stub ─────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_figlet(_: *const c_char) -> *mut c_char {
    alloc_c_string("")
}

// ── Promise stubs (minimal — needed for linking) ────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_new() -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_free(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_retain(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_resolve(_: *mut c_void, _: *const c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_reject(_: *mut c_void, _: *const c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_fulfill(_: *mut c_void, _: *const c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_fulfill_owned(_: *mut c_void, _: *const c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_state(_: *const c_void) -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_pending(_: *const c_void) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_take_value(_: *mut c_void) -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_value_ptr(_: *const c_void) -> *const c_void {
    ptr::null()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_error_code(_: *const c_void) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_error_message(_: *const c_void) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_resolve_void(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_reject_pending(_: *mut c_void, _: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_propagate_failure(_: *mut c_void, _: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_clone_aggregate_error(_: *const c_void) -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_aggregate_error_at(
    _: *const c_void,
    _: usize,
) -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_aggregate_error_count(_: *const c_void) -> usize {
    0
}

// ── Async stubs ─────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_async_block_on(_: *mut c_void) -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_new() -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_free(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_retain(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_schedule(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_wake(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_box(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_string(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_copy_array(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_string_array(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_aggregate_error(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_promise_closure_context(_: *mut c_void) {}

// ── Regex stubs (basic — real regex needs a WASM-compatible crate) ───────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_new(_: *const c_char, _: *const c_char) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_exec(
    _: *const c_char,
    _: *const c_char,
    _: i64,
) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_exec_all(_: *const c_char, _: *const c_char) -> *mut c_char {
    alloc_c_string("[]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_replace(
    _: *const c_char,
    _: *const c_char,
    _: *const c_char,
) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_split(_: *const c_char, _: *const c_char) -> *mut c_char {
    alloc_c_string("[]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_get_source(_: *const c_char) -> *mut c_char {
    alloc_c_string("")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_get_flags(_: *const c_char) -> *mut c_char {
    alloc_c_string("")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_to_string(_: *const c_char) -> *mut c_char {
    alloc_c_string("")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_has_flag(_: *const c_char, _: i64) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_search_regex(
    _: *const c_char,
    _: *const c_char,
    _: i64,
) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_matches_regex(_: *const c_char, _: *const c_char) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_count_occurrences(_: *const c_char, _: *const c_char) -> i64 {
    0
}

// ── Net stubs ───────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_resolve(_: *const c_char) -> *mut c_char {
    alloc_c_string("[]")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_parse_ip_address(_: *const c_char) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_parse_socket_address(_: *const c_char) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_ping(_: *const c_char, _: i32) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_reverse_lookup(_: *const c_char) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_supports_icmp() -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_traceroute(_: *const c_char, _: i32, _: i32) -> *mut c_char {
    alloc_c_string("[]")
}

// ── Temporal stubs ──────────────────────────────────────────────────────────

/// On wasm32, Instant is { i64 seconds, u32 nanoseconds } = 12 bytes.
#[repr(C)]
pub struct WasmInstant {
    seconds: i64,
    nanoseconds: u32,
}

/// On wasm32, ZonedDateTime is { i64 seconds, u32 nanoseconds, i32 time_zone } = 16 bytes.
#[repr(C)]
pub struct WasmZonedDateTime {
    seconds: i64,
    nanoseconds: u32,
    time_zone: i32,
}

/// On wasm32, TemporalErrorTaken is { ptr code, ptr message } = 8 bytes.
#[repr(C)]
pub struct WasmTemporalErrorTaken {
    code: *mut c_char,
    message: *mut c_char,
}

/// Codegen calls: `tyrus_temporal_instant_now(out: *mut Instant) -> void`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_now(out: *mut WasmInstant) {
    if !out.is_null() {
        unsafe {
            (*out).seconds = 1735689600; // 2025-01-01T00:00:00Z
            (*out).nanoseconds = 0;
        }
    }
}

/// Codegen calls: `tyrus_temporal_take_error(out: *mut TemporalErrorTaken) -> void`.
/// WASM stubs never set errors, so this zeroes the struct (no error).
#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_take_error(out: *mut WasmTemporalErrorTaken) {
    if !out.is_null() {
        unsafe {
            ptr::write_bytes(out, 0, 1);
        }
    }
}

/// Codegen calls: `tyrus_temporal_instant_to_string(instant: *const Instant) -> *mut c_char`.
/// Returns a fixed ISO-8601 string for the stub instant.
#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_to_string(
    instant: *const WasmInstant,
) -> *mut c_char {
    if instant.is_null() {
        return alloc_c_string("1970-01-01T00:00:00Z");
    }
    let inst = unsafe { &*instant };
    let secs = inst.seconds;
    let mut buf = [0u8; 64];
    let mut pos = 0;
    // Simple integer-to-decimal for seconds since epoch.
    let mut val = if secs < 0 { -secs } else { secs } as u64;
    let mut digits = [0u8; 20];
    let mut ndigits = 0usize;
    if val == 0 {
        digits[0] = b'0';
        ndigits = 1;
    } else {
        while val > 0 {
            digits[ndigits] = b'0' + (val % 10) as u8;
            val /= 10;
            ndigits += 1;
        }
        digits[..ndigits].reverse();
    }
    if secs < 0 {
        buf[pos] = b'-';
        pos += 1;
    }
    // Pad to at least 10 digits (seconds).
    let pad = 10usize.saturating_sub(ndigits);
    for _ in 0..pad {
        buf[pos] = b'0';
        pos += 1;
    }
    for i in 0..ndigits {
        buf[pos] = digits[i];
        pos += 1;
    }
    // Append a fixed time component (all stubs use midnight UTC).
    let suffix = b".000000000Z";
    let mut i = 0;
    while i < suffix.len() {
        buf[pos] = suffix[i];
        pos += 1;
        i += 1;
    }
    alloc_c_string(core::str::from_utf8(&buf[..pos]).unwrap_or("1970-01-01T00:00:00Z"))
}

/// Codegen calls: `tyrus_temporal_timezone_from(name: *const c_char) -> i32`.
/// Returns a fixed ordinal (0 = UTC) for any timezone name in the stub.
#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_timezone_from(_name: *const c_char) -> i32 {
    0 // UTC ordinal
}

/// Codegen calls: `tyrus_temporal_instant_to_zoned_date_time(
///     instant: *const Instant, time_zone: i32, out: *mut ZonedDateTime
/// ) -> void`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_to_zoned_date_time(
    instant: *const WasmInstant,
    time_zone: i32,
    out: *mut WasmZonedDateTime,
) {
    if !out.is_null() {
        let (secs, nanos) = if !instant.is_null() {
            unsafe { ((*instant).seconds, (*instant).nanoseconds) }
        } else {
            (0i64, 0u32)
        };
        unsafe {
            (*out).seconds = secs;
            (*out).nanoseconds = nanos;
            (*out).time_zone = time_zone;
        }
    }
}

/// Stubs for all remaining temporal functions the codegen may reference.
/// Each stub returns a safe default or zero-filled struct.

#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_from(_input: *const c_char, out: *mut WasmInstant) {
    if !out.is_null() {
        unsafe {
            (*out).seconds = 0;
            (*out).nanoseconds = 0;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_from_epoch_milliseconds(
    milliseconds: i64,
    out: *mut WasmInstant,
) {
    if !out.is_null() {
        unsafe {
            (*out).seconds = milliseconds / 1000;
            (*out).nanoseconds = ((milliseconds % 1000) * 1_000_000) as u32;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_to_epoch_milliseconds(
    instant: *const WasmInstant,
) -> i64 {
    if instant.is_null() {
        return 0;
    }
    let inst = unsafe { &*instant };
    inst.seconds * 1000 + (inst.nanoseconds / 1_000_000) as i64
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_add_duration(
    instant: *const WasmInstant,
    _duration: *const u8,
    out: *mut WasmInstant,
) {
    if !out.is_null() {
        let (secs, nanos) = if !instant.is_null() {
            unsafe { ((*instant).seconds, (*instant).nanoseconds) }
        } else {
            (0i64, 0u32)
        };
        unsafe {
            (*out).seconds = secs;
            (*out).nanoseconds = nanos;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_subtract_duration(
    instant: *const WasmInstant,
    _duration: *const u8,
    out: *mut WasmInstant,
) {
    if !out.is_null() {
        let (secs, nanos) = if !instant.is_null() {
            unsafe { ((*instant).seconds, (*instant).nanoseconds) }
        } else {
            (0i64, 0u32)
        };
        unsafe {
            (*out).seconds = secs;
            (*out).nanoseconds = nanos;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_instant_equals(
    left: *const WasmInstant,
    right: *const WasmInstant,
) -> i32 {
    if left.is_null() || right.is_null() {
        return 0;
    }
    let l = unsafe { &*left };
    let r = unsafe { &*right };
    if l.seconds == r.seconds && l.nanoseconds == r.nanoseconds {
        1
    } else {
        0
    }
}

// ── Set stubs (needed for linking) ──────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_set_new() -> *mut c_void {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_set_free(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_set_add(_: *mut c_void, _: *const u8) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_set_has(_: *const c_void, _: *const u8) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_set_delete(_: *mut c_void, _: *const u8) -> i64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_set_size(_: *const c_void) -> usize {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_set_values(_: *const c_void, _: *mut crate::types::TyrusArray) {}

// ── setjmp / longjmp for WASM try/catch ────────────────────────────────────
//
// WASM doesn't have native setjmp/longjmp. The codegen uses them for
// try/catch: _setjmp saves a jmp_buf, returns 0 on first call; longjmp
// restores and causes _setjmp to return non-zero.
//
// For the WASM sandbox (ephemeral instance, single-threaded), we implement
// this via a thread-local jmp_buf that stores the "return slot" pointer.
// _setjmp stores a pointer to its own return-value slot; longjmp writes the
// desired value there and uses `core::hint::unreachable_unchecked` to unwind
// back to the setjmp site. Because WASM doesn't support computed gotos, we
// use a simpler approach: _setjmp always returns 0 on first call and longjmp
// triggers a trap. For full try/catch support the codegen should use a
// different strategy on wasm32 (e.g., error codes), but for the playground
// this is sufficient since temporal stubs never actually error.

#[no_mangle]
pub unsafe extern "C" fn _setjmp(_buf: *mut c_void) -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn longjmp(_buf: *mut c_void, _val: i32) {
    // WASM trap: try/catch across function boundaries is not supported
    // in the playground sandbox. Temporal stubs never error, so this
    // path should not be reached during normal execution.
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    std::process::abort();
}
